//! Task 7 search benchmark: which FTS5 strategy finds Thai substrings?
//!   python spikes/thai-search/fetch_corpus.py 10000
//!   cargo run --release -p thai-text --example search_bench
//!
//! Known-item queries: two consecutive Thai words taken from a document, typed without a space
//! (as a user would). Ground truth = every document whose raw text contains that substring.
use std::collections::HashSet;
use std::time::Instant;

use rusqlite::Connection;
use serde_json::{json, Value};
use thai_text::{segment_words, to_fts_text};

const QUERIES: usize = 30;

fn load() -> Vec<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spikes/thai-search/corpus.jsonl");
    std::fs::read_to_string(path)
        .expect("run spikes/thai-search/fetch_corpus.py first")
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap()["text"].as_str().unwrap().to_string())
        .collect()
}

fn is_thai(s: &str) -> bool {
    s.chars().all(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))
}

fn make_queries(docs: &[String]) -> Vec<(String, HashSet<usize>)> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while out.len() < QUERIES {
        let d = (i * 7919) % docs.len();
        i += 1;
        let words = segment_words(&docs[d]);
        let mid = words.len() / 2;
        let Some(pair) = words.get(mid..).and_then(|w| w.windows(2).find(|p| is_thai(p[0]) && is_thai(p[1])))
        else { continue };
        let q = format!("{}{}", pair[0], pair[1]);
        if q.chars().count() < 4 || !docs[d].contains(&q) || out.iter().any(|(x, _)| x == &q) {
            continue;
        }
        let truth: HashSet<usize> = docs.iter().enumerate().filter(|(_, t)| t.contains(&q)).map(|(k, _)| k).collect();
        out.push((q, truth));
    }
    out
}

struct Strategy {
    name: &'static str,
    tokenizer: &'static str,
    index_text: fn(&str) -> String,
    query: fn(&str) -> String,
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn p95(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() as f64 * 0.95).ceil() as usize).saturating_sub(1)]
}

fn run(docs: &[String], queries: &[(String, HashSet<usize>)], s: &Strategy) -> Value {
    let dir = tempfile_dir();
    let db_path = dir.join(format!("{}-{}.db", s.name, docs.len()));
    let _ = std::fs::remove_file(&db_path);
    let mut conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(&format!("CREATE VIRTUAL TABLE t USING fts5(body, tokenize='{}');", s.tokenizer)).unwrap();
    let t = Instant::now();
    let tx = conn.transaction().unwrap();
    {
        let mut ins = tx.prepare("INSERT INTO t(rowid, body) VALUES (?1, ?2)").unwrap();
        for (k, d) in docs.iter().enumerate() {
            ins.execute(rusqlite::params![k as i64, (s.index_text)(d)]).unwrap();
        }
    }
    tx.commit().unwrap();
    let build_s = t.elapsed().as_secs_f64();
    let mut recalls = Vec::new();
    let mut lat = Vec::new();
    let mut st = conn.prepare("SELECT rowid FROM t WHERE t MATCH ?1 ORDER BY rank LIMIT 10").unwrap();
    for (q, truth) in queries {
        let mq = (s.query)(q);
        let mut hits = Vec::new();
        for rep in 0..5 {
            let t = Instant::now();
            hits = st.query_map([&mq], |r| r.get::<_, i64>(0)).unwrap().map(|r| r.unwrap() as usize).collect();
            if rep > 0 {
                lat.push(t.elapsed().as_secs_f64() * 1000.0);
            }
        }
        let found = hits.iter().filter(|h| truth.contains(h)).count();
        recalls.push(found as f64 / truth.len().min(10) as f64);
    }
    drop(st);
    drop(conn);
    let size = std::fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    json!({
        "strategy": s.name, "docs": docs.len(),
        "recall_at_10": (recalls.iter().sum::<f64>() / recalls.len() as f64 * 1000.0).round() / 1000.0,
        "p95_ms": (p95(lat) * 100.0).round() / 100.0,
        "index_build_s": (build_s * 10.0).round() / 10.0,
        "db_mb": size / 1_000_000,
    })
}

fn tempfile_dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join("acs-thai-search");
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn main() {
    let docs = load();
    let strategies = [
        Strategy { name: "unicode61_raw", tokenizer: "unicode61", index_text: |d| d.to_string(), query: quote },
        Strategy { name: "trigram", tokenizer: "trigram", index_text: |d| d.to_string(), query: quote },
        Strategy {
            name: "presegmented_unicode61",
            tokenizer: "unicode61",
            index_text: to_fts_text,
            query: |q| quote(&to_fts_text(q)),
        },
    ];
    let small = &docs[..300.min(docs.len())];
    for set in [small, &docs[..]] {
        let queries = make_queries(set);
        if set.len() == docs.len() {
            let qs: Vec<Value> = queries.iter().map(|(q, t)| json!({"query": q, "relevant_docs": t.len()})).collect();
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spikes/thai-search/queries.json");
            std::fs::write(path, serde_json::to_string_pretty(&qs).unwrap()).unwrap();
        }
        for s in &strategies {
            println!("{}", run(set, &queries, s));
        }
    }
}
