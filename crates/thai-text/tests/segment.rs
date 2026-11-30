use thai_text::{display_width, segment_words, to_fts_text};

#[test]
fn thai_words_are_split_without_spaces() {
    assert_eq!(segment_words("ฉันกินข้าว"), vec!["ฉัน", "กิน", "ข้าว"]);
}

#[test]
fn mixed_thai_english_and_numbers_keep_their_tokens() {
    let t = segment_words("ใช้ AI ทำคลิป TikTok 60 วินาที");
    for w in ["AI", "TikTok", "60", "วินาที", "คลิป"] {
        assert!(t.contains(&w), "{w} missing from {t:?}");
    }
    assert!(!t.iter().any(|w| w.trim().is_empty()), "no whitespace tokens: {t:?}");
}

#[test]
fn mai_yamok_stays_with_the_word_before_it() {
    let t = segment_words("เด็กๆ เล่น");
    assert!(t.iter().all(|w| !w.starts_with('ๆ')), "{t:?}");
    assert!(t.contains(&"เด็กๆ"), "{t:?}");
}

#[test]
fn display_width_ignores_combining_vowels_and_tone_marks() {
    assert_eq!(display_width("ที่"), 1);
    assert_eq!(display_width("กิน"), 2);
    assert_eq!(display_width("ปู่"), 1);
    assert_eq!(display_width("AI"), 2);
}

#[test]
fn fts_text_is_space_separated_words() {
    assert_eq!(to_fts_text("ฉันกินข้าว"), "ฉัน กิน ข้าว");
    assert_eq!(to_fts_text("ใช้ AI ทำคลิป"), "ใช้ AI ทำ คลิป");
}
