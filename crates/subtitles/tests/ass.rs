use std::path::Path;
use std::process::Command;

use serde_json::Value;
use subtitles::{build_ass, build_srt, build_vtt, layout_words, Cue, SubtitleStyle, Variant, WordTiming};
use thai_text::display_width;
use timeline::{Ticks, TICKS_PER_SECOND};

fn ms(v: i64) -> Ticks {
    Ticks(v * TICKS_PER_SECOND / 1000)
}

fn cues() -> Vec<Cue> {
    let raw: Value = serde_json::from_str(include_str!("fixtures/word_timings.json")).unwrap();
    raw.as_array()
        .unwrap()
        .iter()
        .map(|c| Cue {
            start: ms(c["start_ms"].as_i64().unwrap()),
            end: ms(c["end_ms"].as_i64().unwrap()),
            words: c["words"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| WordTiming {
                    text: w[0].as_str().unwrap().into(),
                    start: ms(w[1].as_i64().unwrap()),
                    end: ms(w[2].as_i64().unwrap()),
                })
                .collect(),
        })
        .collect()
}

fn dialogue_lines(ass: &str) -> Vec<&str> {
    ass.lines().filter(|l| l.starts_with("Dialogue:")).collect()
}

fn k_total_cs(dialogue: &str) -> i64 {
    dialogue.split("{\\k").skip(1).map(|p| p.split('}').next().unwrap().parse::<i64>().unwrap()).sum()
}

#[test]
fn srt_and_vtt_use_their_own_timestamp_formats() {
    let srt = build_srt(&cues(), Variant::Vertical9x16);
    assert!(srt.starts_with("1\n00:00:01,250 --> 00:00:04,100\n"), "{srt}");
    let vtt = build_vtt(&cues(), Variant::Vertical9x16);
    assert!(vtt.starts_with("WEBVTT\n\n00:00:01.250 --> 00:00:04.100\n"), "{vtt}");
}

#[test]
fn karaoke_durations_add_up_to_each_cue() {
    let ass = build_ass(&cues(), &SubtitleStyle::default(), Variant::Vertical9x16);
    let d = dialogue_lines(&ass);
    assert_eq!(d.len(), 2);
    assert!(d[0].contains("0:00:01.25,0:00:04.10"), "{}", d[0]);
    assert!((k_total_cs(d[0]) - 285).abs() <= 1, "{}", k_total_cs(d[0]));
    assert!((k_total_cs(d[1]) - 270).abs() <= 1, "{}", k_total_cs(d[1]));
}

#[test]
fn layout_never_splits_a_word_and_respects_width() {
    for variant in [Variant::Vertical9x16, Variant::Horizontal16x9] {
        for cue in cues() {
            let lines = layout_words(&cue.words, variant.max_cols());
            let flat: Vec<usize> = lines.iter().flatten().copied().collect();
            assert_eq!(flat, (0..cue.words.len()).collect::<Vec<_>>(), "every word once, in order");
            for line in &lines {
                let text: String = line.iter().map(|&i| cue.words[i].text.as_str()).collect();
                assert!(display_width(text.trim()) <= variant.max_cols() || line.len() == 1, "{text:?}");
            }
        }
    }
    let narrow = layout_words(&cues()[0].words, 6);
    assert!(narrow.len() > 1, "a narrow width must wrap: {narrow:?}");
}

#[test]
fn braces_in_text_cannot_inject_ass_tags() {
    let ass = build_ass(&cues(), &SubtitleStyle::default(), Variant::Horizontal16x9);
    let d = dialogue_lines(&ass)[1];
    assert!(d.contains("\\{วันนี้\\}"), "{d}");
    assert!(ass.contains("PlayResX: 1920") && ass.contains("PlayResY: 1080"));
}

#[test]
fn thai_karaoke_renders_with_libass_in_real_ffmpeg() {
    let ffmpeg = render::locate_ffmpeg().expect("ffmpeg");
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let dir = tempfile::tempdir().unwrap();
    let ass_path = dir.path().join("ซับ.ass");
    std::fs::write(&ass_path, build_ass(&cues(), &SubtitleStyle::default(), Variant::Vertical9x16)).unwrap();
    let out_png = std::env::var("ACS_SUBTITLE_PNG")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| dir.path().join("frame.png"));
    let filter = format!(
        "subtitles={}:fontsdir={}",
        render::escape_filter_path(&ass_path.to_string_lossy()),
        render::escape_filter_path(&fonts.to_string_lossy())
    );
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "color=c=0x203040:s=1080x1920:d=5"])
        .args(["-ss", "3.0", "-vf", &filter, "-frames:v", "1"])
        .arg(&out_png)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(std::fs::metadata(&out_png).unwrap().len() > 10_000, "frame should contain rendered text");
}

fn one_cue(texts: &[&str]) -> Vec<Cue> {
    let words = texts
        .iter()
        .enumerate()
        .map(|(i, t)| WordTiming { text: (*t).into(), start: ms(i as i64 * 300), end: ms(i as i64 * 300 + 280) })
        .collect();
    vec![Cue { start: ms(0), end: ms(texts.len() as i64 * 300), words }]
}

#[test]
fn ass_text_cannot_inject_backslash_codes_or_new_events() {
    let ass = build_ass(
        &one_cue(&["สวัสดี", r"\N", r"a\hb", "x\nDialogue: 0,0:00:00.00,0:09:00.00,Default,,0,0,0,,pwned", "{\\b1}"]),
        &SubtitleStyle::default(),
        Variant::Vertical9x16,
    );
    let d = dialogue_lines(&ass);
    assert_eq!(d.len(), 1, "a newline in word text must not create a second event:\n{ass}");
    let text = d[0].splitn(10, ',').nth(9).unwrap();
    // A user's backslash becomes a look-alike that libass does not interpret.
    assert!(text.contains("＼N") && text.contains("a＼hb"), "{text}");
    assert!(!text.contains(r"\h") && !text.contains(r"{\b1}"), "no override codes from word text: {text}");
    assert!(!text.contains('\n') && !text.contains('\r'));
}

#[test]
fn srt_vtt_neutralize_arrow_and_blank_lines() {
    let c = one_cue(&["ก่อน", " --> ", "\n\nหลัง"]);
    for out in [build_srt(&c, Variant::Vertical9x16), build_vtt(&c, Variant::Vertical9x16)] {
        let body: Vec<&str> = out.lines().filter(|l| !l.is_empty() && *l != "WEBVTT" && *l != "1").collect();
        assert_eq!(body.iter().filter(|l| l.contains("-->")).count(), 1, "only the timing line has an arrow:\n{out}");
        let cue_block = out.trim_start_matches("WEBVTT\n\n").trim_end();
        assert!(!cue_block.contains("\n\n"), "a blank line would end the cue early:\n{out}");
        assert!(out.contains("ก่อน") && out.contains("หลัง"));
    }
}
