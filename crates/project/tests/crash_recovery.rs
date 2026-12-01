//! M1 exit criterion: kill the process while editing, reopen, nothing completed is lost.
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use project::ProjectPackage;
use timeline::{Clip, EditGroup, EditOp, FrameRate, Ticks, Timeline};

const S: i64 = 705_600_000;

/// Deterministic edit number `n` (1-based) applied at timeline revision `n - 1`.
fn group(n: i64) -> EditGroup {
    let op = if n % 5 == 0 {
        EditOp::TrimClip { clip_id: format!("c{}", n - 1), in_ticks: Ticks(0), out_ticks: Ticks(S / 4) }
    } else {
        EditOp::InsertClip {
            clip: Clip {
                id: format!("c{n}"),
                track_id: format!("v{}", n % 3),
                asset_id: "A".into(),
                start: Ticks(n * S),
                source_in: Ticks(0),
                source_out: Ticks(S / 2),
                scene_id: None,
            },
        }
    };
    EditGroup { ops: vec![op] }
}

/// Child mode: edit forever, announcing each edit only after `commit_edit` returned.
#[test]
fn crash_child_entry() {
    let Ok(dir) = std::env::var("ACS_CRASH_CHILD") else { return };
    let mut p = ProjectPackage::open(&PathBuf::from(dir)).unwrap();
    let id = std::env::var("ACS_CRASH_TIMELINE").unwrap();
    for n in 1.. {
        p.commit_edit(&id, &group(n), (n - 1) as u64, "user").unwrap();
        println!("committed {n}");
    }
}

#[test]
fn killed_during_editing_reopens_at_last_completed_edit() {
    for (round, kill_after) in [50usize, 137, 251, 333, 420].into_iter().enumerate() {
        let t = tempfile::tempdir().unwrap();
        let mut p = ProjectPackage::create(t.path(), &format!("crash{round}")).unwrap();
        let id = p.create_timeline("main", FrameRate { num: 30, den: 1 }).unwrap();
        let dir = p.dir().to_path_buf();
        p.close().unwrap();

        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["crash_child_entry", "--exact", "--nocapture", "--test-threads=1"])
            .env("ACS_CRASH_CHILD", &dir)
            .env("ACS_CRASH_TIMELINE", &id)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut last = 0i64;
        let mut seen = 0;
        for line in BufReader::new(child.stdout.take().unwrap()).lines() {
            let line = line.unwrap();
            if let Some(n) = line.strip_prefix("committed ") {
                last = n.parse().unwrap();
                seen += 1;
                if seen == kill_after {
                    child.kill().unwrap();
                    break;
                }
            }
        }
        child.wait().unwrap();

        let q = ProjectPackage::open(&dir).expect("project opens after a crash");
        let tl = q.load_timeline(&id).unwrap();
        let rev = tl.revision() as i64;
        assert!(rev >= last, "round {round}: lost completed edits: loaded {rev} < announced {last}");
        let mut expected = Timeline::new();
        for n in 1..=rev {
            expected.apply_group(&group(n), (n - 1) as u64).unwrap();
        }
        assert_eq!(tl.snapshot(), expected.snapshot(), "round {round}: half-applied or corrupt state");
        q.close().unwrap();
    }
}
