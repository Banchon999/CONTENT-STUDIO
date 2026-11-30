use thai_text::{break_lines, display_width, segment_words};

fn assert_whole_words(text: &str, lines: &[String]) {
    let words = segment_words(text);
    let joined: String = lines.concat().split_whitespace().collect();
    let original: String = text.split_whitespace().collect();
    assert_eq!(joined, original, "no characters lost or added: {lines:?}");
    // every line boundary must fall on a word boundary of the original text
    let mut pos = 0;
    let boundaries: Vec<usize> = words
        .iter()
        .scan(0usize, |acc, w| {
            *acc += w.chars().filter(|c| !c.is_whitespace()).count();
            Some(*acc)
        })
        .collect();
    for line in &lines[..lines.len().saturating_sub(1)] {
        pos += line.chars().filter(|c| !c.is_whitespace()).count();
        assert!(boundaries.contains(&pos), "line {line:?} ends inside a word; lines={lines:?}");
    }
}

#[test]
fn lines_respect_width_and_never_cut_words() {
    let text = "วันนี้เราจะมาเล่าเรื่องปู่ที่น้ำตกญี่ปุ่นกับฤๅษีที่อยู่บนภูเขาสูงมาก";
    let lines = break_lines(text, 12);
    assert!(lines.len() > 1, "{lines:?}");
    for l in &lines {
        assert!(display_width(l) <= 12 || segment_words(l).len() == 1, "{l:?} too wide");
    }
    assert_whole_words(text, &lines);
}

#[test]
fn prices_and_percentages_are_not_split() {
    let lines = break_lines("ราคา 1,250 บาท ลด 50% วันนี้", 10);
    assert!(lines.iter().any(|l| l.contains("1,250")), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("50%")), "{lines:?}");
}

#[test]
fn a_single_overlong_word_gets_its_own_line() {
    let lines = break_lines("ก Supercalifragilistic ข", 8);
    assert_eq!(lines, vec!["ก", "Supercalifragilistic", "ข"]);
}

#[test]
fn spaces_do_not_start_or_end_lines() {
    for l in break_lines("ใช้ AI ทำคลิป TikTok ได้ภายใน 60 วินาที", 8) {
        assert_eq!(l, l.trim(), "{l:?}");
    }
}

#[test]
fn spaced_mai_yamok_never_starts_a_line() {
    let lines = break_lines("เด็ก ๆ ชอบมาก", 4);
    assert!(lines.iter().all(|l| !l.starts_with('ๆ')), "{lines:?}");
    assert!(thai_text::segment_words("เด็ก ๆ ชอบ").iter().all(|w| *w != "ๆ"));
    assert!(!thai_text::to_fts_text("เด็ก ๆ ชอบ").split(' ').any(|w| w == "ๆ"));
}
