# Spike result — Project Pack / Unpack (Task 3)

Command (run on each machine): `cargo test -p project --release -- --ignored pack_perf --nocapture`
Target: Pack ≤ 60 s and Unpack ≤ 60 s for a 2 GB project (Spec §15).

| Machine | Spec | Pack | Unpack | Pass |
|---|---|---|---|---|
| Cloud Linux (baseline, NVMe, 4 vCPU) | — | 4.8 s | 2.8 s | ✅ |
| GitHub windows-latest (1 GB, `pack-bench`) | runner | 7.4 s | 1.3 s | ✅ |
| G (NVIDIA) | _fill in_ | PENDING-USER | PENDING-USER | |
| C (Intel) | _fill in_ | PENDING-USER | PENDING-USER | |

Functional tests (`cargo test -p project`): 16/16 pass on Linux — integrity (SHA-256 per file), truncated pack, unfinished `.partial`, Thai file names with paths > 260 chars, external-asset collection, lineage (Imported / Replaced / Diverged / UpToDate).
