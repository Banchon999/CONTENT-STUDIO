use project::{ProjectError, ProjectPackage};
use timeline::{Clip, EditError, EditGroup, EditOp, FrameRate, Ticks, Timeline};

const S: i64 = 705_600_000;
const FPS30: FrameRate = FrameRate { num: 30, den: 1 };

pub fn insert(n: i64) -> EditGroup {
    EditGroup {
        ops: vec![EditOp::InsertClip {
            clip: Clip {
                id: format!("c{n}"),
                track_id: "v1".into(),
                asset_id: "A".into(),
                start: Ticks(n * S),
                source_in: Ticks(0),
                source_out: Ticks(S / 2),
                scene_id: None,
            },
        }],
    }
}

fn setup() -> (tempfile::TempDir, ProjectPackage, String) {
    let t = tempfile::tempdir().unwrap();
    let mut p = ProjectPackage::create(t.path(), "ไทม์ไลน์").unwrap();
    let id = p.create_timeline("หลัก", FPS30).unwrap();
    (t, p, id)
}

#[test]
fn committed_edits_survive_close_and_reopen() {
    let (_t, mut p, id) = setup();
    let rev0 = p.revision().unwrap();
    for n in 0..3 {
        p.commit_edit(&id, &insert(n), n as u64, "user").unwrap();
    }
    let before = p.load_timeline(&id).unwrap().snapshot();
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    let q = ProjectPackage::open(&dir).unwrap();
    let tl = q.load_timeline(&id).unwrap();
    assert_eq!(tl.revision(), 3);
    assert_eq!(tl.snapshot(), before);
    assert_eq!(q.revision().unwrap(), rev0 + 3, "each edit bumps the project revision");
    q.close().unwrap();
}

#[test]
fn undo_survives_reopen_and_can_continue_after_it() {
    let (_t, mut p, id) = setup();
    p.commit_edit(&id, &insert(0), 0, "user").unwrap();
    p.commit_edit(&id, &insert(1), 1, "user").unwrap();
    assert_eq!(p.undo_edit(&id, "user").unwrap(), 3);
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    let mut q = ProjectPackage::open(&dir).unwrap();
    let tl = q.load_timeline(&id).unwrap();
    assert_eq!(tl.revision(), 3);
    assert!(tl.clip("c1").is_none() && tl.clip("c0").is_some());
    assert_eq!(q.undo_edit(&id, "user").unwrap(), 4, "undo history is rebuilt from the journal");
    assert!(q.load_timeline(&id).unwrap().clip("c0").is_none());
    q.close().unwrap();
}

#[test]
fn stale_base_revision_is_rejected_and_nothing_written() {
    let (_t, mut p, id) = setup();
    p.commit_edit(&id, &insert(0), 0, "user").unwrap();
    let rev = p.revision().unwrap();
    let err = p.commit_edit(&id, &insert(1), 0, "agent:editor").unwrap_err();
    assert!(matches!(err, ProjectError::Edit(EditError::RevisionMismatch { .. })), "{err:?}");
    assert_eq!(p.revision().unwrap(), rev);
    assert_eq!(p.load_timeline(&id).unwrap().revision(), 1);
    p.close().unwrap();
}

#[test]
fn snapshot_then_replay_equals_full_replay() {
    let (_t, mut p, id) = setup();
    let mut fresh = Timeline::new();
    for n in 0..450 {
        p.commit_edit(&id, &insert(n), n as u64, "user").unwrap();
        fresh.apply_group(&insert(n), n as u64).unwrap();
    }
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    let q = ProjectPackage::open(&dir).unwrap();
    assert_eq!(q.timeline_snapshot_revisions(&id).unwrap(), vec![200, 400]);
    let tl = q.load_timeline(&id).unwrap();
    assert_eq!(tl.revision(), 450);
    assert_eq!(tl.snapshot(), fresh.snapshot());
    q.close().unwrap();
}
