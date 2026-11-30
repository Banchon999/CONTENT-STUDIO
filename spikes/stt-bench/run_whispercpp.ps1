# Task 10 — whisper.cpp on Windows. Prereq: whisper-cli.exe (CUDA build on G; CPU/Vulkan/OpenVINO build on C)
# and a ggml model (e.g. ggml-large-v3-turbo.bin on G, ggml-small.bin / ggml-medium.bin on C).
# Run from repo root:
#   pwsh spikes/stt-bench/run_whispercpp.ps1 -Cli C:\whisper\whisper-cli.exe -Model C:\whisper\ggml-large-v3-turbo.bin -Audio spikes\stt-bench\refs\edge_60s.wav -Out hyp-wcpp.json
param([string]$Cli, [string]$Model, [string]$Audio, [string]$Out = "hyp-whispercpp.json")
$ErrorActionPreference = "Stop"
$wav16 = [System.IO.Path]::ChangeExtension((New-TemporaryFile).FullName, ".wav")
ffmpeg -hide_banner -loglevel error -y -i $Audio -ac 1 -ar 16000 $wav16
$base = [System.IO.Path]::ChangeExtension($wav16, $null).TrimEnd('.')
$sw = [System.Diagnostics.Stopwatch]::StartNew()
& $Cli -m $Model -f $wav16 -l th -ojf -of $base | Out-Null
$sw.Stop()
python spikes/stt-bench/whispercpp_to_hyp.py "$base.json" $Out
Write-Host ("whisper.cpp transcribe_seconds={0:N1} -> {1}" -f $sw.Elapsed.TotalSeconds, $Out)
