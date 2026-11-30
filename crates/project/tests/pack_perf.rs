//! Run on each Windows machine: `cargo test -p project --release -- --ignored pack_perf --nocapture`
mod common;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::{Duration, Instant};

use project::{pack, unpack, ProjectPackage, UnpackOutcome};

const TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const FILE_BYTES: u64 = 100 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(60);

#[test]
#[ignore]
fn pack_perf_2gb_pack_and_unpack_under_60s_each() {
    let root = tempfile::tempdir().unwrap();
    let mut p = ProjectPackage::create(root.path(), "perf").unwrap();
    let mut x: u64 = 0x9E3779B97F4A7C15;
    for i in 0..(TOTAL_BYTES / FILE_BYTES) {
        let src = root.path().join(format!("src{i}.mp4"));
        let mut w = BufWriter::new(File::create(&src).unwrap());
        let mut chunk = vec![0u8; 1 << 20];
        for _ in 0..(FILE_BYTES >> 20) {
            for b in chunk.chunks_mut(8) {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                b.copy_from_slice(&x.to_le_bytes()[..b.len()]);
            }
            w.write_all(&chunk).unwrap();
        }
        drop(w);
        p.import_asset_copy(&src, &format!("clip{i}.mp4")).unwrap();
        std::fs::remove_file(src).unwrap();
    }
    p.commit_revision("perf").unwrap();
    let dir = p.dir().to_path_buf();
    p.close().unwrap();

    let out = root.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let t = Instant::now();
    let m = pack(&dir, &out, &common::opts("bench")).unwrap();
    let pack_time = t.elapsed();

    let dest = root.path().join("dest");
    std::fs::create_dir(&dest).unwrap();
    let t = Instant::now();
    let outcome = unpack(&out.join(&m.file_name), &dest).unwrap();
    let unpack_time = t.elapsed();
    assert!(matches!(outcome, UnpackOutcome::Imported { .. }));
    println!("RESULT pack={:.1}s unpack={:.1}s size={} MiB", pack_time.as_secs_f64(), unpack_time.as_secs_f64(), TOTAL_BYTES >> 20);
    assert!(pack_time <= LIMIT, "pack took {pack_time:?}");
    assert!(unpack_time <= LIMIT, "unpack took {unpack_time:?}");
}
