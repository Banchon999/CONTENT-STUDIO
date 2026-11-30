# Windows version of make_test_project.sh. usage: pwsh spikes/preview-common/make_test_project.ps1 -Out <dir> [-Seconds 60]
param([string]$Out, [int]$Seconds = 60)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $Out | Out-Null
function Enc($src, $name) {
  ffmpeg -hide_banner -loglevel error -y -f lavfi -i $src -t $Seconds -c:v libx264 -profile:v high -preset veryfast `
    -g 15 -keyint_min 15 -sc_threshold 0 -bf 0 -pix_fmt yuv420p -b:v 2M -movflags +faststart (Join-Path $Out "${name}_h264.mp4")
  ffmpeg -hide_banner -loglevel error -y -f lavfi -i $src -t $Seconds -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -row-mt 1 `
    -g 15 -keyint_min 15 -pix_fmt yuv420p -b:v 2M -movflags +faststart (Join-Path $Out "${name}_vp9.mp4")
}
foreach ($aspect in "9x16", "16x9") {
  $s = if ($aspect -eq "9x16") { "540x960" } else { "960x540" }
  Enc "testsrc2=s=${s}:r=30" "v1_$aspect"
  Enc "smptehdbars=s=${s}:r=30,hue=h=t*20" "v2_$aspect"
  Enc "rgbtestsrc=s=${s}:r=30,rotate=t:c=black" "v3_$aspect"
}
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "sine=f=440:d=$Seconds" -c:a pcm_s16le (Join-Path $Out "a1.wav")
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "anoisesrc=c=pink:a=0.1:d=$Seconds" -c:a pcm_s16le (Join-Path $Out "a2.wav")
