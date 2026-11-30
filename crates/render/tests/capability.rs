use std::collections::BTreeSet;

use render::{check_required, locate_ffmpeg, parse_encoders, parse_filters, probe_capabilities, CapsError};

const ENCODERS: &str = include_str!("fixtures/encoders_linux.txt");
const FILTERS: &str = include_str!("fixtures/filters_full.txt");

#[test]
fn parses_encoder_names_only() {
    let e = parse_encoders(ENCODERS);
    assert!(e.contains("libx264") && e.contains("h264_nvenc") && e.contains("aac"));
    assert!(!e.contains("Encoders:") && !e.contains("------") && !e.contains("="));
}

#[test]
fn parses_filter_names_only() {
    let f = parse_filters(FILTERS);
    for name in ["subtitles", "ass", "loudnorm", "overlay", "amix"] {
        assert!(f.contains(name), "{name}");
    }
    assert!(!f.contains("Filters:"));
}

#[test]
fn missing_required_features_are_listed() {
    let encoders = parse_encoders(ENCODERS);
    let mut filters = parse_filters(FILTERS);
    assert!(check_required(&encoders, &filters).is_ok());
    filters.remove("loudnorm");
    filters.remove("subtitles");
    match check_required(&encoders, &filters) {
        Err(CapsError::Missing(m)) => assert_eq!(m, vec!["loudnorm".to_string(), "subtitles".to_string()]),
        other => panic!("{other:?}"),
    }
    assert!(matches!(check_required(&BTreeSet::new(), &parse_filters(FILTERS)), Err(CapsError::Missing(m)) if m == vec!["libx264"]));
}

#[test]
fn real_probe_reports_version_and_only_verified_hardware() {
    let ffmpeg = locate_ffmpeg().expect("ffmpeg on PATH or ACS_FFMPEG");
    let caps = probe_capabilities(&ffmpeg).unwrap();
    assert!(caps.version.starts_with("ffmpeg version"), "{}", caps.version);
    assert!(caps.encoders.contains("libx264"));
    // On the Linux CI/cloud boxes there is no GPU: encoders that are compiled in but unusable must not be reported.
    if cfg!(target_os = "linux") && std::env::var("ACS_HAS_GPU").is_err() {
        assert!(caps.hw.is_empty(), "listed is not usable: {:?}", caps.hw);
    }
}

#[test]
fn parses_ffmpeg9_filter_listing_with_two_char_flags() {
    // Real output of FFmpeg 9.1 on Windows (CI): the flag column shrank to two characters.
    let f = parse_filters(include_str!("fixtures/filters_ffmpeg9_windows.txt"));
    for name in ["aap", "abench", "ass", "loudnorm", "overlay", "subtitles"] {
        assert!(f.contains(name), "{name} missing from {f:?}");
    }
    assert!(!f.contains("=") && !f.contains("Filters:") && !f.contains("Timeline"), "{f:?}");
}
