//! Subtitle output from word timings: ASS with per-word karaoke highlight (burned in via libass),
//! plus SRT / VTT sidecar files for platform captions.
use thai_text::display_width;
use timeline::{Ticks, TICKS_PER_SECOND};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordTiming {
    /// Word as spoken. Include a trailing space when the text has one (e.g. between English words).
    pub text: String,
    pub start: Ticks,
    pub end: Ticks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cue {
    pub start: Ticks,
    pub end: Ticks,
    pub words: Vec<WordTiming>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Vertical9x16,
    Horizontal16x9,
}

impl Variant {
    /// Default maximum line width in display columns.
    pub fn max_cols(self) -> usize {
        match self {
            Variant::Vertical9x16 => 20,
            Variant::Horizontal16x9 => 40,
        }
    }
    fn play_res(self) -> (u32, u32) {
        match self {
            Variant::Vertical9x16 => (1080, 1920),
            Variant::Horizontal16x9 => (1920, 1080),
        }
    }
    /// Bottom margin; vertical platforms cover the lower part of the frame with their UI.
    fn margin_v(self) -> u32 {
        match self {
            Variant::Vertical9x16 => 420,
            Variant::Horizontal16x9 => 80,
        }
    }
    fn font_size(self) -> u32 {
        match self {
            Variant::Vertical9x16 => 80,
            Variant::Horizontal16x9 => 64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleStyle {
    pub font_name: String,
    pub bold: bool,
    /// Colour of words already spoken (ASS &HAABBGGRR).
    pub highlight: String,
    /// Colour of words not yet spoken.
    pub base: String,
    pub outline_colour: String,
    pub outline: u32,
}

impl Default for SubtitleStyle {
    fn default() -> Self {
        Self {
            font_name: "Sarabun".into(),
            bold: true,
            highlight: "&H0000E5FF".into(),
            base: "&H00FFFFFF".into(),
            outline_colour: "&H00000000".into(),
            outline: 5,
        }
    }
}

fn to_ms(t: Ticks) -> i64 {
    (t.0 * 1000 + TICKS_PER_SECOND / 2).div_euclid(TICKS_PER_SECOND)
}

fn to_cs(t: Ticks) -> i64 {
    (t.0 * 100 + TICKS_PER_SECOND / 2).div_euclid(TICKS_PER_SECOND)
}

fn hms(ms: i64) -> (i64, i64, i64, i64) {
    (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

fn ts_srt(t: Ticks) -> String {
    let (h, m, s, ms) = hms(to_ms(t));
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

fn ts_vtt(t: Ticks) -> String {
    ts_srt(t).replace(',', ".")
}

fn ts_ass(t: Ticks) -> String {
    let cs = to_cs(t);
    format!("{}:{:02}:{:02}.{:02}", cs / 360_000, cs / 6000 % 60, cs / 100 % 60, cs % 100)
}

/// Greedy layout of timed words into lines (indices into `words`). Words are never split;
/// a word wider than `max_cols` gets its own line.
pub fn layout_words(words: &[WordTiming], max_cols: usize) -> Vec<Vec<usize>> {
    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut text = String::new();
    for (i, w) in words.iter().enumerate() {
        let candidate = format!("{text}{}", w.text);
        if !current.is_empty() && display_width(candidate.trim()) > max_cols {
            lines.push(std::mem::take(&mut current));
            text.clear();
            text.push_str(w.text.trim_start());
        } else {
            text = candidate;
        }
        current.push(i);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Word text as a single line: line breaks become spaces (a newline would end a cue or an ASS event).
fn one_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

/// SRT/VTT cue text: one line per layout line, no blank lines, and no `-->` (it would read as timing).
fn line_texts(cue: &Cue, variant: Variant) -> Vec<String> {
    layout_words(&cue.words, variant.max_cols())
        .iter()
        .map(|l| {
            let text: String = l.iter().map(|&i| one_line(&cue.words[i].text)).collect();
            text.replace("-->", "→").split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .filter(|l| !l.is_empty())
        .collect()
}

/// ASS event text from user words: backslashes become a look-alike (U+FF3C) so `\N`, `\h`, `\b1`…
/// are shown, not interpreted; braces are escaped; line breaks become spaces.
fn escape_ass(s: &str) -> String {
    one_line(s).replace('\\', "＼").replace('{', "\\{").replace('}', "\\}")
}

pub fn build_srt(cues: &[Cue], variant: Variant) -> String {
    let mut out = String::new();
    for (n, c) in cues.iter().enumerate() {
        out += &format!("{}\n{} --> {}\n{}\n\n", n + 1, ts_srt(c.start), ts_srt(c.end), line_texts(c, variant).join("\n"));
    }
    out
}

pub fn build_vtt(cues: &[Cue], variant: Variant) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for c in cues {
        out += &format!("{} --> {}\n{}\n\n", ts_vtt(c.start), ts_vtt(c.end), line_texts(c, variant).join("\n"));
    }
    out
}

/// One Dialogue per cue. `\k` durations (centiseconds) run from each word's start to the next word's
/// start (the last to the cue end), plus a leading pause, so they add up to the cue length.
pub fn build_ass(cues: &[Cue], style: &SubtitleStyle, variant: Variant) -> String {
    let (w, h) = variant.play_res();
    let mut out = format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: {w}\nPlayResY: {h}\nWrapStyle: 2\nScaledBorderAndShadow: yes\n\n\
         [V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, \
         Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         Style: Default,{},{},{},{},{},&H80000000,{},0,0,0,100,100,0,0,1,{},0,2,60,60,{},222\n\n\
         [Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        style.font_name,
        variant.font_size(),
        style.highlight,
        style.base,
        style.outline_colour,
        if style.bold { -1 } else { 0 },
        style.outline,
        variant.margin_v(),
    );
    for c in cues {
        let lines = layout_words(&c.words, variant.max_cols());
        let mut text = String::new();
        let mut prev_cs = to_cs(c.start);
        if let Some(first) = c.words.first() {
            let lead = to_cs(first.start) - prev_cs;
            if lead > 0 {
                text += &format!("{{\\k{lead}}}");
                prev_cs += lead;
            }
        }
        for (li, line) in lines.iter().enumerate() {
            if li > 0 {
                text += "\\N";
            }
            for (pos, &i) in line.iter().enumerate() {
                let until = c.words.get(i + 1).map_or(c.end, |n| n.start);
                let k = to_cs(until) - prev_cs;
                prev_cs += k;
                let mut word = c.words[i].text.clone();
                if pos == line.len() - 1 {
                    word = word.trim_end().to_string();
                }
                text += &format!("{{\\k{k}}}{}", escape_ass(&word));
            }
        }
        out += &format!("Dialogue: 0,{},{},Default,,0,0,0,,{}\n", ts_ass(c.start), ts_ass(c.end), text);
    }
    out
}

/// Result of rendering Thai text with and without each kind of stacked mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkCheck {
    /// (sample, score) per case: top-edge shift in px or extra lit pixels, depending on the case.
    pub cases: Vec<(String, i64)>,
    /// Cases whose marks added (almost) no ink: the renderer dropped them.
    pub failed: Vec<String>,
    pub ok: bool,
}

#[derive(Clone, Copy)]
enum Measure {
    /// A tone mark stacked above an upper vowel must raise the text's top edge (≥ 0.06 em).
    /// Reference (HarfBuzz hb-view, 160 px): Sarabun 40 px, Noto Sans Thai 36 px; broken libass: 0–6 px.
    TopShift,
    /// The marks must add ink.
    Ink,
}

const FONT_PX: i64 = 160;
const MARK_CASES: &[(&str, &str, Measure)] = &[
    ("ที่", "ที", Measure::TopShift),
    ("ญี่", "ญี", Measure::TopShift),
    ("ปู่", "ปู", Measure::Ink),
    ("ป่า", "ปา", Measure::Ink),
    ("น้ำ", "น้า", Measure::Ink),
];
const REPEAT: usize = 4;
const MIN_INK_PER_MARK: i64 = 40;
const MIN_TOP_SHIFT: i64 = FONT_PX * 6 / 100;

/// (lit pixel count, first lit row) of `text` rendered by libass.
fn lit_pixels(ffmpeg: &std::path::Path, font: &str, fonts_dir: Option<&std::path::Path>, text: &str) -> std::io::Result<(i64, i64)> {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("acs-markcheck-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let ass = dir.join("m.ass");
    // Large glyphs so a single tone mark is many pixels; no outline so only glyph ink counts.
    std::fs::write(
        &ass,
        format!(
            "[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\nWrapStyle: 2\n\n[V4+ Styles]\n\
             Format: Name, Fontname, Fontsize, PrimaryColour, OutlineColour, BorderStyle, Outline, Shadow, Alignment\n\
             Style: M,{font},{FONT_PX},&H00FFFFFF,&H00000000,1,0,0,5\n\n[Events]\n\
             Format: Layer, Start, End, Style, Text\nDialogue: 0,0:00:00.00,0:00:01.00,M,{}\n",
            escape_ass(text)
        ),
    )?;
    let mut filter = format!("subtitles={}", render_escape(&ass.to_string_lossy()));
    if let Some(f) = fonts_dir {
        filter += &format!(":fontsdir={}", render_escape(&f.to_string_lossy()));
    }
    let out = std::process::Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=black:s=1920x1080:d=1", "-ss", "0.5"])
        .args(["-vf", &filter, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .output()?;
    let _ = std::fs::remove_dir_all(&dir);
    if !out.status.success() {
        return Err(std::io::Error::other(String::from_utf8_lossy(&out.stderr).to_string()));
    }
    let lit = out.stdout.iter().filter(|&&p| p > 96).count() as i64;
    let top = out.stdout.chunks(1920).position(|row| row.iter().any(|&p| p > 96)).unwrap_or(1080) as i64;
    Ok((lit, top))
}

// Same quoting as render::escape_filter_path (kept local to avoid a dependency on the render crate).
fn render_escape(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let mut level1 = String::new();
    for c in normalized.chars() {
        if matches!(c, '\'' | ':' | '\\' | '=') {
            level1.push('\\');
        }
        level1.push(c);
    }
    format!("'{}'", level1.replace('\'', r"'\''"))
}

/// Render each case with and without its marks. Missing ink means the renderer drops stacked marks
/// with this font (seen with libass 0.17.1 + Sarabun / Noto Sans Thai in M0).
pub fn check_thai_marks(ffmpeg: &std::path::Path, font: &str, fonts_dir: Option<&std::path::Path>) -> std::io::Result<MarkCheck> {
    let mut cases = Vec::new();
    let mut failed = Vec::new();
    for (with, without, measure) in MARK_CASES {
        let (ink_a, top_a) = lit_pixels(ffmpeg, font, fonts_dir, &with.repeat(REPEAT))?;
        let (ink_b, top_b) = lit_pixels(ffmpeg, font, fonts_dir, &without.repeat(REPEAT))?;
        let (score, pass) = match measure {
            Measure::TopShift => (top_b - top_a, top_b - top_a >= MIN_TOP_SHIFT),
            Measure::Ink => (ink_a - ink_b, ink_a - ink_b >= MIN_INK_PER_MARK * REPEAT as i64),
        };
        if !pass {
            failed.push(with.to_string());
        }
        cases.push((with.to_string(), score));
    }
    Ok(MarkCheck { ok: failed.is_empty(), cases, failed })
}
