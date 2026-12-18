# Yappr installer: puts yappr.exe in this folder (downloading the release if it isn't here yet), downloads the
# speech and voice models (~750 MB, one time, skipped if they are already on this PC), and adds a Start Menu
# shortcut. No Python needed.
#
#   powershell -ExecutionPolicy Bypass -File install.ps1            # install + Start Menu shortcut, then start Yappr
#   powershell -ExecutionPolicy Bypass -File install.ps1 -NoShortcut -NoStart
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Channel main     # follow every change to main
#   powershell -ExecutionPolicy Bypass -File install.ps1 -FromZip yappr-windows-x64.zip   # install a downloaded build
#
# Updates: Yappr updates itself from GitHub releases (see crates/yappr/src/updater.rs). -Channel picks how, and is
# saved in .yappr-update in this folder: "releases" (the default: each published release), "main" (every change
# merged to main) or "off". Without -Channel, an existing choice is kept. A development folder (git hooks set up,
# or branches besides main) starts with "off", so the updater never touches work in progress.
param([switch]$NoShortcut, [switch]$NoStart, [ValidateSet("releases", "main", "off")][string]$Channel, [string]$FromZip)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$exe = Join-Path $root "yappr.exe"
$asset = "yappr-windows-x64.zip"

function Step($n, $text) { Write-Host ""; Write-Host "  [$n/3] $text" -ForegroundColor Yellow }
function Ok($text) { Write-Host "        $([char]0x2713) $text" -ForegroundColor Green }

Write-Host ""
Write-Host "  Yappr: talk instead of type. Setting things up (a few minutes the first time, mostly downloads)." -ForegroundColor White

# How this folder updates. Decided first, so a new copy downloads the right build.
$channelFile = Join-Path $root ".yappr-update"
$firstTime = -not (Test-Path $channelFile)
$isClone = (Test-Path (Join-Path $root ".git")) -and (Get-Command git -ErrorAction SilentlyContinue)
$eap = $ErrorActionPreference
$ErrorActionPreference = "Continue"  # a git message on stderr must not stop the install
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
$ErrorActionPreference = $eap
$chosen = (Get-Content $channelFile -TotalCount 1).Trim()

Step 1 "Getting Yappr"
function Install-Zip($zip) {
  $tmp = Join-Path ([IO.Path]::GetTempPath()) ("yappr-install-" + [guid]::NewGuid().ToString("N"))
  Expand-Archive -Path $zip -DestinationPath $tmp -Force
  if (-not (Test-Path (Join-Path $tmp "yappr.exe"))) { throw "$zip has no yappr.exe" }
  Get-ChildItem $tmp | ForEach-Object { Copy-Item $_.FullName -Destination $root -Recurse -Force }
  Remove-Item $tmp -Recurse -Force
}
# Does this yappr.exe run? (Running install.ps1 again repairs a broken copy.)
function Test-Works($path) {
  if (-not (Test-Path $path)) { return $false }
  try { (Start-Process -FilePath $path -ArgumentList "--selfcheck" -WindowStyle Hidden -Wait -PassThru).ExitCode -eq 0 } catch { $false }
}
if ($FromZip) {
  Install-Zip (Resolve-Path $FromZip)
  Ok "Installed from $FromZip"
} elseif (Test-Works $exe) {
  Ok "Yappr is here already"
} else {
  if (Test-Path $exe) { Write-Host "        The Yappr here doesn't start, so it's being replaced." }
  $api = if ($chosen -eq "main") {
    if ($env:YAPPR_UPDATE_EDGE_URL) { $env:YAPPR_UPDATE_EDGE_URL } else { "https://api.github.com/repos/jerahsiegal-source/yappr/releases/tags/edge" }
  } else {
    if ($env:YAPPR_UPDATE_RELEASES_URL) { $env:YAPPR_UPDATE_RELEASES_URL } else { "https://api.github.com/repos/jerahsiegal-source/yappr/releases/latest" }
  }
  $rel = Invoke-RestMethod -Uri $api -TimeoutSec 30 -Headers @{ "User-Agent" = "Yappr-installer" }
  $zipAsset = $rel.assets | Where-Object { $_.name -eq $asset } | Select-Object -First 1
  if (-not $zipAsset) { throw "The latest release has no Windows download yet." }
  $sha = $null
  if ($zipAsset.digest -and $zipAsset.digest.StartsWith("sha256:")) { $sha = $zipAsset.digest.Substring(7) }
  else {
    $sumAsset = $rel.assets | Where-Object { $_.name -eq "$asset.sha256" } | Select-Object -First 1
    if (-not $sumAsset) { throw "The release has no checksum, so it can't be checked." }
    $sha = ((Invoke-WebRequest -Uri $sumAsset.browser_download_url -UseBasicParsing -TimeoutSec 30).Content -split "\s+")[0]
  }
  $zip = Join-Path ([IO.Path]::GetTempPath()) $asset
  Invoke-WebRequest -Uri $zipAsset.browser_download_url -OutFile $zip -UseBasicParsing -TimeoutSec 600
  $got = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
  if ($got -ne $sha.ToLower()) { Remove-Item $zip; throw "The download didn't match its checksum. Nothing was installed." }
  Install-Zip $zip
  Remove-Item $zip
  Ok "Downloaded Yappr $($rel.tag_name) (checksum verified)"
}
Ok "Updates: $chosen"
if (Test-Path (Join-Path $root ".venv")) {
  Write-Host "        The old Python environment (.venv) isn't used any more. You can delete it to save space."
}

Step 2 "Downloading the speech engine and read-aloud voice (one time, about 750 MB). They run on this PC, so your voice never leaves it."
$p = Start-Process -FilePath $exe -ArgumentList "--download-models" -NoNewWindow -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "The model download failed. Check your internet connection and run install.ps1 again." }
Ok "Models ready"

Step 3 "Adding Yappr to the Start Menu"
if (-not $NoShortcut) {
  $programs = [Environment]::GetFolderPath("Programs")
  $old = Join-Path $programs "Murmur.lnk"  # old name; its command no longer works
  if (Test-Path $old) { Remove-Item $old; Write-Host "        Removed the old Murmur shortcut." }
  $lnk = Join-Path $programs "Yappr.lnk"
  $s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
  $s.TargetPath = $exe
  $s.Arguments = ""
  $s.WorkingDirectory = $root
  $s.Description = "Yappr - hotkey dictation, read-aloud and meeting notes"
  $s.IconLocation = "$exe,0"
  $s.Save()
  Ok "Start Menu shortcut created"
} else { Ok "Skipped (-NoShortcut)" }
Write-Host ""
Write-Host "  All set." -ForegroundColor Green
Write-Host "  Yappr lives in the bar at the bottom of your screen and the tray icon by the clock."
Write-Host "  Hold Ctrl+Win in any text box and talk. Next time, start it from the Start Menu."
if (-not $NoStart) {
  Start-Process -FilePath $exe -WorkingDirectory $root
  Write-Host "  Starting Yappr now: a welcome window will show you around." -ForegroundColor White
}
