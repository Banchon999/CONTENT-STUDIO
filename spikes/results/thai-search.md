# Spike result — Thai full-text search (Task 7)

Corpus: Thai Wikipedia sample (wikimedia/wikipedia 20231101.th via HF datasets-server, first 3,000 chars per article,
CC BY-SA; downloaded by `spikes/thai-search/fetch_corpus.py`, not committed). 30 known-item queries = two consecutive
Thai words from a document typed without a space; ground truth = every document containing that substring
(`spikes/thai-search/queries.json`). Command: `cargo run --release -p thai-text --example search_bench`.
Machine: cloud Linux, 4 vCPU (search is CPU-bound and fast; Windows numbers expected similar).

| Strategy | Docs | Recall@10 | P95 query | Index build | DB size |
|---|---|---|---|---|---|
| unicode61 on raw text (baseline) | 300 | 0.249 | 0.12 ms | 0.1 s | 2 MB |
| trigram | 300 | **1.000** | 0.29 ms | 0.2 s | 4 MB |
| pre-segmented (ICU dictionary) + unicode61 | 300 | 0.929 | 0.29 ms | 0.1 s | 2 MB |
| unicode61 on raw text (baseline) | 10,000 | 0.379 | 1.07 ms | 2.7 s | 77 MB |
| trigram | 10,000 | **1.000** | 2.0 ms | 5.9 s | 120 MB |
| pre-segmented (ICU dictionary) + unicode61 | 10,000 | 0.888 | 9.07 ms | 3.6 s | 74 MB |

Targets: Recall@10 ≥ 0.9 and P95 < 500 ms at 10,000 docs → **trigram passes**; pre-segmented narrowly misses (0.888);
the default tokenizer fails as predicted (Thai runs become one token).

Caveats:
- Ground truth is substring-based, which favours trigram by construction. Pre-segmented misses happen when the
  dictionary segments the same characters differently in context — that is also what a user would experience.
- trigram cannot match queries shorter than 3 characters; index is ~1.6× larger.

Recommendation for ADR-017: **trigram as the primary Thai index**, plus the pre-segmented column for word-level ranking
and for 1–2 character queries (fallback). Segmentation code (crate `thai-text`) is shared with subtitle line breaking.

Spec inconsistency to resolve in ADR-017 (§2.4 vs §3.3): the knowledge index is owned by the Python worker but Thai
segmentation lives in Rust. Options: (a) build `thai-text` as a Python wheel with PyO3 (one implementation), or
(b) move the knowledge index into Rust Core. With trigram as primary, Python needs segmentation only for the secondary column.
