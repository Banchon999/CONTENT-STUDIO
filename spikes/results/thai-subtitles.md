# Spike result — Thai subtitles (Task 8)

## ⚠️ Finding: libass drops stacked Thai marks with modern Thai fonts

On the cloud Linux box (FFmpeg 6.1.1, **libass 0.17.1**, HarfBuzz 8.3) burned-in subtitles lose the tone mark
that stacks above an upper vowel (ที่ → ที, ญี่ → ญี) and, in running text, other stacked marks (ปู่, น้ำ's nikhahit)
with **Sarabun** and **Noto Sans Thai**. HarfBuzz itself shapes these fonts correctly (hb-view renders them fine), and the
TLWG font **Loma** renders correctly through libass. FFmpeg's `drawtext` also misplaces marks. So the bug is in the
renderer path, not in our ASS output.

Evidence: `thai-subtitles/linux-karaoke.png` (Sarabun, broken), `Sarabun.png`, `Noto_Sans_Thai.png` (broken),
`Loma.png` (correct). Investigation ruled out: karaoke tags, bold, outline, ASS `Encoding`, `fontsdir` vs fontconfig.

## Automated check (so the app never ships broken Thai)

`subtitles::check_thai_marks(ffmpeg, font, fonts_dir)` renders ที่/ญี่ vs ที/ญี and requires the text's top edge to rise
≥ 0.06 em (correct rendering per HarfBuzz reference: Sarabun 40 px, Noto 36 px at 160 px; broken libass: 0–6 px), plus
ink checks for ปู่ / ป่า / น้ำ.

| Font | Cloud Linux (libass 0.17.1) | G (Windows) | C (Windows) |
|---|---|---|---|
| Sarabun (bundled, OFL) | ✗ fails ที่, ญี่ | CI runner (FFmpeg 9.1 gyan full): ✓ visually correct · G/C PENDING-USER | PENDING-USER |
| Noto Sans Thai (bundled, OFL) | ✗ fails ที่, ญี่ | CI runner: ✓ visually correct · G/C PENDING-USER | PENDING-USER |
| Loma (TLWG) | ✓ | not on Windows | not on Windows |
| Leelawadee UI (Windows) | n/a | CI runner: check flags น้ำ but the image is correct (check too strict for this font) | PENDING-USER |
| Tahoma (Windows) | n/a | CI runner: ✓ visually correct | PENDING-USER |

Run on each Windows machine (FFmpeg full build on PATH):
`cargo run --release -p subtitles --example font_check -- spikes\results\thai-subtitles\<G or C>`
and **look at the PNGs** — the automated check is a guard, the eye is the final judge.

**Windows result (GitHub windows-latest, FFmpeg 9.1 gyan.dev full, via the test-kit workflow):** all four fonts render
ที่ / ญี่ปุ่น / น้ำ / ปู่ correctly — the libass problem is specific to the Linux build (libass 0.17.1). On Windows the
bundled Sarabun / Noto Sans Thai are usable; keep `check_thai_marks` as a startup guard.

## Options for ADR-017 (decide after the Windows run)

1. **Per-machine font allowlist:** run `check_thai_marks` at startup / when FFmpeg changes, offer only fonts that pass
   (cheap; depends on the Windows FFmpeg's libass version).
2. **Newer libass:** FFmpeg Windows "full" builds usually ship a newer libass — may already be fixed.
3. **Own subtitle rasteriser** (HarfBuzz/rustybuzz shaping + a 2D rasteriser → transparent PNG/overlay track):
   most robust and identical on every machine; needed if Windows also fails and we want Sarabun/Noto.

## Other results (automated, Linux)

`cargo test -p subtitles` — 7/7: SRT `00:00:01,250` / VTT `00:00:01.250`, karaoke `\k` durations sum to each cue
(±1 cs), words never split across lines and width respected for 9:16 (20 cols) and 16:9 (40 cols), `{}` in text cannot
inject ASS tags, real FFmpeg/libass render of the karaoke ASS succeeds, font check passes a known-good font.
