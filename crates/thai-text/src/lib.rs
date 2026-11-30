//! Thai text utilities shared by search indexing and subtitle layout.
//! Thai is written without spaces between words, so word boundaries come from ICU's dictionary segmenter.
use icu_segmenter::options::WordBreakInvariantOptions;
use icu_segmenter::WordSegmenter;
use unicode_segmentation::UnicodeSegmentation;

const MAI_YAMOK: char = 'ๆ';
const OPENING: &[char] = &['(', '[', '{', '“', '‘', '«', '<'];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Space,
    Punct,
}

/// Byte ranges of segments, with ไม้ยมก merged into the preceding word.
fn segments(text: &str) -> Vec<(usize, usize, Kind)> {
    let seg = WordSegmenter::new_dictionary(WordBreakInvariantOptions::default());
    let mut out: Vec<(usize, usize, Kind)> = Vec::new();
    let mut start = 0;
    for (end, wt) in seg.segment_str(text).iter_with_word_type() {
        if end == 0 {
            continue;
        }
        let s = &text[start..end];
        let kind = if s.chars().all(char::is_whitespace) {
            Kind::Space
        } else if wt.is_word_like() {
            Kind::Word
        } else {
            Kind::Punct
        };
        let n = out.len();
        let spaced_yamok = s.starts_with(MAI_YAMOK)
            && n >= 2
            && out[n - 1].2 == Kind::Space
            && out[n - 2].2 == Kind::Word
            && out[n - 1].1 == start;
        match out.last_mut() {
            Some(prev) if s.starts_with(MAI_YAMOK) && prev.2 == Kind::Word && prev.1 == start => prev.1 = end,
            // Royal Institute spelling "เด็ก ๆ": keep word, space and ๆ together so ๆ never starts a line.
            _ if spaced_yamok => {
                out.pop();
                out[n - 2].1 = end;
            }
            _ => out.push((start, end, kind)),
        }
        start = end;
    }
    out
}

/// Word-like tokens (letters and numbers); whitespace and punctuation are dropped.
pub fn segment_words(text: &str) -> Vec<&str> {
    segments(text).into_iter().filter(|s| s.2 == Kind::Word).map(|(a, b, _)| &text[a..b]).collect()
}

/// Text for an FTS5 `unicode61` column: words separated by single spaces.
pub fn to_fts_text(text: &str) -> String {
    segment_words(text)
        .iter()
        .map(|w| w.chars().filter(|c| *c != MAI_YAMOK && !c.is_whitespace()).collect::<String>())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Columns a string occupies: one per grapheme cluster, so Thai above/below vowels and tone marks add nothing.
pub fn display_width(s: &str) -> usize {
    s.graphemes(true).filter(|g| !g.chars().all(char::is_whitespace) || *g == " ").count()
}

/// Units that must never be split: a word plus attached punctuation (e.g. `50%`, `(ราคา`).
fn units(text: &str) -> Vec<(String, bool)> {
    let mut units: Vec<(String, bool)> = Vec::new(); // (text, is_space)
    let mut carry_open = String::new();
    for (a, b, kind) in segments(text) {
        let s = &text[a..b];
        match kind {
            Kind::Space => units.push((" ".into(), true)),
            Kind::Punct if s.chars().all(|c| OPENING.contains(&c)) => carry_open.push_str(s),
            Kind::Punct => match units.last_mut() {
                Some((prev, false)) => prev.push_str(s),
                _ => units.push((std::mem::take(&mut carry_open) + s, false)),
            },
            Kind::Word => units.push((std::mem::take(&mut carry_open) + s, false)),
        }
    }
    if !carry_open.is_empty() {
        units.push((carry_open, false));
    }
    units
}

/// Greedy line breaking at word boundaries. A unit wider than `max_cols` gets a line of its own.
pub fn break_lines(text: &str, max_cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut width = 0;
    let mut pending_space = false;
    for (unit, is_space) in units(text) {
        if is_space {
            pending_space = !line.is_empty();
            continue;
        }
        let w = display_width(&unit);
        let extra = usize::from(pending_space);
        if !line.is_empty() && width + extra + w > max_cols {
            lines.push(std::mem::take(&mut line));
            width = 0;
        } else if pending_space && !line.is_empty() {
            line.push(' ');
            width += 1;
        }
        line.push_str(&unit);
        width += w;
        pending_space = false;
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}
