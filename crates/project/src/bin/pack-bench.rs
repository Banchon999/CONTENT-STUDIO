//! Task 3 benchmark as a standalone program (same steps as tests/pack_perf.rs):
//! build a 2 GB project in a temp folder, Pack it, Unpack it, print one JSON line. Target ≤ 60 s each.
//!   pack-bench [--machine G] [--gb 2] [--dir D:\somewhere]   (needs ~3× the size in free disk space)
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

use project::{pack, unpack, PackOptions, ProjectPackage, UnpackOutcome};

fn arg(a: &[String], f: &str) -> Option<String> {
    a.iter().position(|x| x == f).and_then(|i| a.get(i + 1).cloned())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let machine = arg(&a, "--machine").unwrap_or_else(|| "unknown".into());
    let gb: u64 = arg(&a, "--gb").and_then(|s| s.parse().ok()).unwrap_or(2);
    let base = arg(&a, "--dir").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let root = base.join(format!("acs-pack-bench-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let file_bytes: u64 = 100 << 20;
    let mut p = ProjectPackage::create(&root, "โปรเจกต์ทดสอบ").unwrap();
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for i in 0..(gb << 30) / file_bytes {
        let src = root.join(format!("src{i}.mp4"));
        let mut w = BufWriter::new(File::create(&src).unwrap());
        let mut chunk = vec![0u8; 1 << 20];
        for _ in 0..(file_bytes >> 20) {
            for b in chunk.chunks_mut(8) {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                b.copy_from_slice(&x.to_le_bytes()[..b.len()]);
            }
            w.write_all(&chunk).unwrap();
        }
        drop(w);
        p.import_asset_copy(&src, &format!("ฉากที่ {i}.mp4")).unwrap();
        std::fs::remove_file(src).unwrap();
    }
    p.commit_revision("bench").unwrap();
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    let out = root.join("out");
    std::fs::create_dir(&out).unwrap();
    let opts = PackOptions { collect_external: false, include_snapshots: false, exclude_global_assets: true, machine_label: machine.clone() };
    let t = Instant::now();
    let m = pack(&dir, &out, &opts).unwrap();
    let pack_s = t.elapsed().as_secs_f64();
    let dest = root.join("dest");
    std::fs::create_dir(&dest).unwrap();
    let t = Instant::now();
    let outcome = unpack(&out.join(&m.file_name), &dest).unwrap();
    let unpack_s = t.elapsed().as_secs_f64();
    let ok = matches!(outcome, UnpackOutcome::Imported { .. });
    println!(
        "{}",
        serde_json::json!({"machine": machine, "gb": gb, "pack_seconds": (pack_s * 10.0).round() / 10.0,
            "unpack_seconds": (unpack_s * 10.0).round() / 10.0, "imported": ok,
            "pass": ok && pack_s <= 60.0 && unpack_s <= 60.0})
    );
    let _ = std::fs::remove_dir_all(&root);
}
