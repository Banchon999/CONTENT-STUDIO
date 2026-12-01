use std::borrow::Cow;

use core_app::logging::{init_logging, redact};

const HEX64: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

#[test]
fn long_hex_tokens_are_redacted() {
    let input = format!("token={HEX64} ok");
    let out = redact(&input);
    assert!(!out.contains(HEX64), "{out}");
    assert_eq!(out, "token=[REDACTED] ok");
}

#[test]
fn bearer_and_api_keys_are_redacted() {
    assert_eq!(redact("Authorization: Bearer abc.def.ghi"), "Authorization: Bearer [REDACTED]");
    assert_eq!(redact("key sk-ant-api03-AAAAAAAAAAAAAAAA end"), "key [REDACTED] end");
    assert_eq!(redact("ACS_CLIENT_TOKEN=whatever123 next"), "ACS_CLIENT_TOKEN=[REDACTED] next");
}

#[test]
fn ordinary_text_is_borrowed_unchanged() {
    let s = "ราคา 1,250 บาท clip 01JDQ8Z3K4M5N6P7Q8R9S0T1V2";
    assert!(matches!(redact(s), Cow::Borrowed(x) if x == s));
}

#[test]
fn logs_are_written_redacted() {
    let dir = tempfile::tempdir().unwrap();
    let guard = init_logging(dir.path()).unwrap();
    tracing::info!(token = %HEX64, "hello from ทดสอบ");
    drop(guard);
    let files: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    let name = files[0].file_name().unwrap().to_string_lossy().to_string();
    assert!(name.starts_with("acs.") && name.ends_with(".log"), "{name}");
    let text = std::fs::read_to_string(&files[0]).unwrap();
    assert!(text.contains("hello from ทดสอบ"), "{text}");
    assert!(!text.contains(HEX64), "{text}");
    assert!(text.lines().all(|l| serde_json::from_str::<serde_json::Value>(l).is_ok()), "JSON lines: {text}");
}
