#!/usr/bin/env bash
# Generate the preview test project: 3 H.264 proxy video tracks (short GOP, no B-frames) + 2 audio tracks.
# usage: spikes/preview-common/make_test_project.sh OUT_DIR [SECONDS=60]
set -euo pipefail
OUT=${1:?out dir}; D=${2:-60}
mkdir -p "$OUT"
# H.264 for Edge/WebView2/Chrome; VP9 for open-source Chromium (no H.264) used in CI/cloud measurement.
enc() {
  ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$1" -t "$D" -c:v libx264 -profile:v high -preset veryfast \
    -g 15 -keyint_min 15 -sc_threshold 0 -bf 0 -pix_fmt yuv420p -b:v 2M -movflags +faststart "$OUT/${2}_h264.mp4"
  ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$1" -t "$D" -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -row-mt 1 \
    -g 15 -keyint_min 15 -pix_fmt yuv420p -b:v 2M -movflags +faststart "$OUT/${2}_vp9.mp4"
}
for aspect in 9x16 16x9; do
  if [ "$aspect" = 9x16 ]; then S=540x960; else S=960x540; fi
  enc "testsrc2=s=$S:r=30" "v1_$aspect"
  enc "smptehdbars=s=$S:r=30,hue=h=t*20" "v2_$aspect"
  enc "rgbtestsrc=s=$S:r=30,rotate=t:c=black" "v3_$aspect"
done
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "sine=f=440:d=$D" -c:a pcm_s16le "$OUT/a1.wav"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "anoisesrc=c=pink:a=0.1:d=$D" -c:a pcm_s16le "$OUT/a2.wav"
ls -la "$OUT"
