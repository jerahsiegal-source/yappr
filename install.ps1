# Yappr installer: creates a local Python environment, installs dependencies, downloads the
# speech and voice models (~750 MB, one time), and optionally adds a Start Menu shortcut.
#
#   powershell -ExecutionPolicy Bypass -File install.ps1            # install + Start Menu shortcut, then start Yappr
#   powershell -ExecutionPolicy Bypass -File install.ps1 -NoShortcut -NoStart
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Channel main     # follow every change to main
#
# Updates: Yappr updates itself from GitHub (see yappr/updater.py). -Channel picks how, and is saved in
# .yappr-update in this folder: "releases" (the default: each published release), "main" (every change
# merged to main) or "off". Without -Channel, an existing choice is kept. A development folder (git hooks
# set up, or branches besides main) starts with "off", so the updater never moves work in progress.
param([switch]$NoShortcut, [switch]$NoStart, [ValidateSet("releases", "main", "off")][string]$Channel)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot

function Step($n, $text) { Write-Host ""; Write-Host "  [$n/4] $text" -ForegroundColor Yellow }
function Ok($text) { Write-Host "        $([char]0x2713) $text" -ForegroundColor Green }

Write-Host ""
Write-Host "  Yappr: talk instead of type. Setting things up (about 5 minutes, mostly downloads)." -ForegroundColor White

# Python 3.10-3.13 (3.14 may lack audio wheels)
$py = $null
foreach ($v in "3.12", "3.13", "3.11", "3.10") {
  try { & py "-$v" -c "import sys" 2>$null; if ($LASTEXITCODE -eq 0) { $py = @("py", "-$v"); break } } catch {}
}
if (-not $py) { throw "Python 3.10-3.13 not found. Install Python 3.12 from python.org (tick 'Add to PATH'), then rerun." }
Step 1 "Setting up Python"
Ok "Using Python $($py[1].TrimStart('-'))"

if (-not (Test-Path "$root\.venv")) { & $py[0] $py[1] -m venv "$root\.venv" }
$venvPy = "$root\.venv\Scripts\python.exe"
& $venvPy -m pip install --quiet --upgrade pip
# The app used to be called Murmur: drop its old package entry from this environment if present.
try { & $venvPy -m pip uninstall --quiet -y murmur-dictation 2>$null } catch {}  # stderr only says "not installed"
# How this folder updates (yappr/updater.py). Decided before installing, so a fresh copy that moves to the
# latest release installs that release's dependencies.
$channelFile = Join-Path $root ".yappr-update"
$firstTime = -not (Test-Path $channelFile)
# git is only asked about a git clone (a zip download has no .git, and may have no git installed), and a git
# message on stderr must not stop the install
$isClone = (Test-Path (Join-Path $root ".git")) -and (Get-Command git -ErrorAction SilentlyContinue)
$eap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
if ($Channel) { Set-Content -Path $channelFile -Value $Channel -Encoding ascii }
elseif ($firstTime -and -not $isClone) { Set-Content -Path $channelFile -Value "releases" -Encoding ascii }
elseif ($firstTime) {
  $hooks = git -C $root config --get core.hooksPath 2>$null
  $branches = @(git -C $root for-each-ref --format="%(refname:short)" refs/heads 2>$null | Where-Object { $_ -ne "main" })
  if ($hooks -or $branches.Count -gt 0) {
    Set-Content -Path $channelFile -Value "off" -Encoding ascii
    Write-Host "        This looks like a development folder, so automatic updates are off here. -Channel releases turns them on."
  } else { Set-Content -Path $channelFile -Value "releases" -Encoding ascii }
}
$chosen = (Get-Content $channelFile -TotalCount 1).Trim()
if ($chosen -eq "releases" -and $firstTime -and $isClone) {
  # A new copy starts from the latest release, not from unreleased work on main. Only an exact copy of its
  # remote branch (no edits, no commits of its own) is moved, and only back to a release it already contains.
  $api = if ($env:YAPPR_UPDATE_RELEASES_URL) { $env:YAPPR_UPDATE_RELEASES_URL } else { "https://api.github.com/repos/jerahsiegal-source/yappr/releases/latest" }
  $upstream = if ($env:YAPPR_UPDATE_URL) { $env:YAPPR_UPDATE_URL } else { "https://github.com/jerahsiegal-source/yappr.git" }
  try {
    $tag = (Invoke-RestMethod -Uri $api -TimeoutSec 15).tag_name
    $clean = -not (git -C $root status --porcelain --untracked-files=no)
    $exact = (git -C $root rev-parse HEAD) -eq (git -C $root rev-parse --verify -q "@{u}" 2>$null)
    if ($tag -and $clean -and $exact) {
      git -C $root fetch --quiet --no-tags $upstream "refs/tags/${tag}:refs/tags/${tag}"
      git -C $root merge-base --is-ancestor $tag HEAD
      if ($LASTEXITCODE -eq 0) { git -C $root reset --quiet --keep $tag; Ok "Starting from the latest release, $tag" }
    }
  } catch { Write-Host "        No published release found yet; staying on this version." }
}
$ErrorActionPreference = $eap
& $venvPy -m pip install --quiet -e "$root"
if ($LASTEXITCODE -ne 0) { throw "Installing Yappr failed. The error above says why." }
Ok "Yappr and its parts are installed"
Ok "Updates: $chosen"

Step 2 "Downloading the speech engine (one time, about 650 MB). It runs on this PC, so your voice never leaves it."
& $venvPy -c "from yappr.stt import Transcriber; import numpy as np; t = Transcriber('nemo-parakeet-tdt-0.6b-v2', 'int8', 4, 0); t.ensure_loaded(); t.transcribe_segments(np.zeros(16000, np.float32)); print('models ready')"
if ($LASTEXITCODE -ne 0) { throw "model download failed" }
Step 3 "Downloading the read-aloud voice (one time, about 100 MB)"
& $venvPy -c "from yappr.config import data_dir; from yappr.tts import Voice; Voice(data_dir()).ensure_loaded(); print('voice ready')"
if ($LASTEXITCODE -ne 0) { throw "voice download failed" }

Step 4 "Adding Yappr to the Start Menu"
if (-not $NoShortcut) {
  $programs = [Environment]::GetFolderPath("Programs")
  $old = Join-Path $programs "Murmur.lnk"  # old name; its command no longer works
  if (Test-Path $old) { Remove-Item $old; Write-Host "Removed the old Murmur shortcut." }
  $lnk = Join-Path $programs "Yappr.lnk"
  $s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
  $s.TargetPath = "$root\.venv\Scripts\pythonw.exe"
  $s.Arguments = "-m yappr"
  $s.WorkingDirectory = $root
  $s.Description = "Yappr - hotkey dictation, read-aloud and meeting notes"
  $s.IconLocation = "$root\yappr\assets\yappr.ico,0"
  $s.Save()
  Ok "Start Menu shortcut created"
} else { Ok "Skipped (-NoShortcut)" }
Write-Host ""
Write-Host "  All set." -ForegroundColor Green
Write-Host "  Yappr lives in the bar at the bottom of your screen and the tray icon by the clock."
Write-Host "  Hold Ctrl+Win in any text box and talk. Next time, start it from the Start Menu."
if (-not $NoStart) {
  Start-Process -FilePath "$root\.venv\Scripts\pythonw.exe" -ArgumentList "-m", "yappr" -WorkingDirectory $root
  Write-Host "  Starting Yappr now: a welcome window will show you around." -ForegroundColor White
}
