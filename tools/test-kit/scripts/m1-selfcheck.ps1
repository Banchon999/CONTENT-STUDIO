# M1 self-check: crash recovery (kill during edits, 5 rounds) + scripted app flow with a screenshot.
# Used by CI and by M1-SELF-CHECK.bat. Writes results into -OutDir.
param([string]$Kit = (Resolve-Path "$PSScriptRoot\.."), [string]$OutDir = "$Kit\results\m1")
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $OutDir | Out-Null
$env:PATH = "$Kit\ffmpeg\bin;$Kit\tools;$env:PATH"
$ok = $true

Write-Host "[1/2] Crash recovery: kill the program while it saves edits (5 rounds) ..."
& "$Kit\bin\crash-recovery-test.exe" --test-threads=1 2>&1 | Tee-Object "$OutDir\crash-recovery.txt"
if ($LASTEXITCODE -ne 0) { $ok = $false; Write-Host "   FAILED" -ForegroundColor Red } else { Write-Host "   OK" -ForegroundColor Green }

Write-Host "[2/2] App: create a Thai-named project, import a clip, preview it ..."
$work = Join-Path ([IO.Path]::GetTempPath()) ("acs-m1-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory $work | Out-Null
$clip = Join-Path $work "คลิปทดสอบ.mp4"
& ffmpeg -hide_banner -loglevel error -y -f lavfi -i "testsrc2=s=1280x720:r=30:d=4" -f lavfi -i "sine=f=440:d=4" `
  -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest $clip
$report = Join-Path $work "report.json"
$env:ACS_DATA_DIR = Join-Path $work "app"; $env:ACS_E2E_SCRIPT = "1"; $env:ACS_E2E_CLIP = $clip; $env:ACS_E2E_REPORT = $report
$p = Start-Process "$Kit\bin\acs-desktop.exe" -PassThru
$deadline = (Get-Date).AddSeconds(90)
while (-not (Test-Path $report) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
Start-Sleep -Seconds 1
try {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save("$OutDir\app-e2e.png")
} catch { Write-Host "   (screenshot failed: $_)" }
if (-not $p.HasExited) { $p.Kill() }
Remove-Item Env:ACS_DATA_DIR, Env:ACS_E2E_SCRIPT, Env:ACS_E2E_CLIP, Env:ACS_E2E_REPORT
if (Test-Path $report) {
  $r = Get-Content $report -Raw -Encoding utf8
  $r | Out-File "$OutDir\app-e2e.json" -Encoding utf8
  Write-Host "   $r"
  if ($r -notmatch '"ok":true') { $ok = $false; Write-Host "   FAILED" -ForegroundColor Red } else { Write-Host "   OK" -ForegroundColor Green }
} else { $ok = $false; Write-Host "   FAILED: the app did not report within 90 s" -ForegroundColor Red }
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
if (-not $ok) { exit 1 }
