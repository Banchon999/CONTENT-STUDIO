# Task 4 — measure startup on a Windows machine (G or C) and check the token is not exposed.
# Prereq (from repo root):  cd python/ai-worker; uv sync; cd ../../apps/desktop; pnpm install; pnpm tauri build --no-bundle
# Run:                      pwsh spikes/ipc-startup/measure.ps1 -Machine G
param([string]$Machine = "G", [int]$Runs = 10, [string]$Exe = "", [string]$OutDir = $PSScriptRoot)
$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot/../.."
$exe = if ($Exe) { $Exe } else { Join-Path $root "target/release/acs-desktop.exe" }
if (-not (Test-Path $exe)) { throw "Build first: pnpm -C apps/desktop tauri build --no-bundle" }
$log = New-TemporaryFile

for ($i = 1; $i -le $Runs; $i++) {
  $env:ACS_EXIT_AFTER_READY = "1"; $env:ACS_STARTUP_LOG = $log.FullName
  $p = Start-Process $exe -PassThru
  if (-not $p.WaitForExit(60000)) { $p.Kill(); throw "run $i did not finish in 60 s" }
}
Remove-Item Env:ACS_EXIT_AFTER_READY, Env:ACS_STARTUP_LOG
$rows = Get-Content $log | ForEach-Object { $_ | ConvertFrom-Json }
function P95($xs) { $s = $xs | Sort-Object; $s[[math]::Ceiling(0.95 * $s.Count) - 1] }
$ui = P95 ($rows | ForEach-Object ui_ready_ms)
$worker = P95 ($rows | ForEach-Object worker_ready_ms)

# Token must not appear in the worker's command line.
Start-Process $exe | Out-Null
Start-Sleep -Seconds 5
$py = Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match "ai_worker" }
$tokenLike = $py | Where-Object { $_.CommandLine -match "[0-9a-f]{64}" }
Get-Process acs-desktop | Stop-Process

$result = [pscustomobject]@{
  machine = $Machine; runs = $rows.Count
  ui_ready_p95_ms = $ui; ui_pass = ($ui -le 3000)
  worker_ready_p95_ms = $worker; worker_pass = ($worker -le 5000)
  worker_seen = [bool]$py; token_on_cmdline = [bool]$tokenLike
}
$result | Format-List
$result | ConvertTo-Json | Out-File -Encoding utf8 (Join-Path $OutDir "startup-$Machine.json")
