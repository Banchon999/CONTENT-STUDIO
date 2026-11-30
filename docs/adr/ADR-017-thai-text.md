# ADR-017: Thai text — search and subtitle rendering

- **Status:** proposed (rendering part needs Windows results) — **Date:** 2026-11-30
- **Evidence:** `spikes/results/thai-search.md`, `spikes/results/thai-subtitles.md`

## Search — decision
**FTS5 `trigram` as the primary Thai index** (Recall@10 1.0, P95 2 ms at 10k Wikipedia articles), plus an ICU-dictionary
pre-segmented `unicode61` column for word ranking and 1–2 character queries. The default tokenizer fails (0.379).
Ownership: the knowledge index stays a derived store; the Rust `thai-text` crate is the single segmentation
implementation (build as a PyO3 wheel if Python needs it, or move the index to Rust — decide in M5).

## Subtitles — finding and options
libass 0.17.1 (Linux) drops stacked Thai marks (ที่, ญี่, น้ำ) with **Sarabun and Noto Sans Thai**; Loma renders correctly;
HarfBuzz alone is correct. `check_thai_marks` detects this automatically (top-edge shift + ink).
**Windows (FFmpeg 9.1 gyan full) renders Sarabun / Noto / Tahoma / Leelawadee UI correctly** — the bug is Linux-build specific.
Options: (1) per-machine font allowlist from the check; (2) newer libass in the Windows FFmpeg build;
(3) own rasteriser (rustybuzz/HarfBuzz shaping → transparent overlay). Decide after `font_check` on G and C.
Layout: karaoke lines are built from timed words (never split), widths by grapheme clusters (marks take no column).
