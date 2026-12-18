# Installs the packaged Yappr on a throwaway Windows PC with no Python, the way a new user would, and checks it.
# Used by .github/workflows/clean-install.yml. NEVER run it on a PC someone uses: it hides every Python, writes to
# the Start Menu and uses the real Yappr data folder. It refuses to run outside GitHub Actions.
#
#   tools\clean_install.ps1 -Zip dist\yappr-windows-x64.zip -Folder C:\Yappr -Harness C:\harness
#
# -Harness: the one Python left, a copy used only to press keys and read results (tools/e2e_rust/run.py). It is
# not on PATH, not in the registry and not where Yappr could know about it.
param([Parameter(Mandatory = $true)][string]$Zip, [string]$Folder = "C:\Yappr", [string]$Harness = "C:\harness")
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true" -or $env:RUNNER_ENVIRONMENT -ne "github-hosted") { throw "Only for a throwaway GitHub Actions PC." }
function Check($ok, $text) { if ($ok) { Write-Host "ok   $text" } else { throw "FAIL $text" } }

Write-Host "== Windows: $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version)"
Write-Host "== hiding every Python on this PC"
Remove-Item -Recurse -Force HKLM:\Software\Python, HKCU:\Software\Python, HKLM:\Software\WOW6432Node\Python -ErrorAction SilentlyContinue
foreach ($i in 1..30) {
  $c = Get-Command python, python3, pythonw, py, pip -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $c) { break }
  Write-Host "     $($c.Source)"
  Rename-Item $c.Source "$($c.Name).hidden"
}
Check (-not (Get-Command python, python3, pythonw, py -ErrorAction SilentlyContinue)) "no Python can be started on this PC"
$tool = "C:\hostedtoolcache\windows\Python"
if (Test-Path $tool) { Rename-Item $tool "Python.hidden" }

Write-Host "== install.ps1 as shipped in the zip"
$unzipped = Join-Path $env:RUNNER_TEMP "download"
Expand-Archive $Zip $unzipped
New-Item -ItemType Directory -Force $Folder | Out-Null
Copy-Item (Join-Path $unzipped "install.ps1") $Folder
$env:YAPPR_FAKE_MIC = (Resolve-Path "crates\yappr-asr\tests\data\short.wav").Path
$env:YAPPR_TEST_CHORD = "ctrl+alt"
$t = Get-Date
powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Folder "install.ps1") -FromZip (Resolve-Path $Zip).Path
Check ($LASTEXITCODE -eq 0) "install.ps1 finished ($([int]((Get-Date) - $t).TotalSeconds) s, with the model downloads)"

$exe = Join-Path $Folder "yappr.exe"
$data = Join-Path $env:LOCALAPPDATA "Yappr"
$log = Join-Path $data "yappr.log"
$end = (Get-Date).AddSeconds(120)
while ((Get-Date) -lt $end -and -not ((Test-Path $log) -and (Select-String -Quiet "window opened \(welcome\)" $log))) { Start-Sleep 1 }
Get-Content $log
Check (Select-String -Quiet "Yappr started" $log) "the installer started Yappr"
Check (Select-String -Quiet "window opened \(welcome\)" $log) "the welcome window opened"
$lnk = Join-Path ([Environment]::GetFolderPath("Programs")) "Yappr.lnk"
Check (Test-Path $lnk) "Start Menu shortcut made"
Check ((New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath -eq $exe) "it starts $exe"
Check ((Get-Content (Join-Path $Folder ".yappr-update")) -eq "releases") "updates follow published releases"
Check (@(Get-Process yappr).Count -ge 1) "yappr.exe is running"
Check (-not (Get-Process python*, pythonw* -ErrorAction SilentlyContinue)) "no Python is running"
Get-Process yappr -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 2
Check (Test-Path (Join-Path $Harness "python.exe")) "the test driver's own Python copy is there"
