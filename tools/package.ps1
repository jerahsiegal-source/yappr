# Packages a built yappr.exe into the release download: yappr-windows-x64.zip and yappr-windows-x64.zip.sha256.
# Used by .github/workflows/release.yml and for a local dry run:
#
#   powershell -ExecutionPolicy Bypass -File tools\package.ps1 -Exe target\release\yappr.exe -Out dist
#
# The packaged exe must pass its own --selfcheck (assets decode, data folder writable, speech engine loads) before the zip is made.
param([Parameter(Mandatory = $true)][string]$Exe, [string]$Out = "dist")
$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$stage = Join-Path $Out "yappr"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $Exe (Join-Path $stage "yappr.exe")
foreach ($f in "install.ps1", "LICENSE", "THIRD-PARTY-NOTICES.md", "README.md", "SECURITY.md", "CHANGELOG.md") {
  Copy-Item (Join-Path $repo $f) $stage
}
# the misaki pronunciation lexicons the read-aloud voice uses (without them it falls back to espeak, less natural)
$lex = Join-Path $repo "crates\yappr-tts\data\lexicon"
if (-not (Test-Path (Join-Path $lex "us_gold.lex"))) { throw "lexicons missing: $lex" }
Copy-Item $lex (Join-Path $stage "lexicons") -Recurse

# the speech engine and the C++ runtime it needs (tools\get_onnxruntime.ps1)
& (Join-Path $PSScriptRoot "get_onnxruntime.ps1")
foreach ($f in "onnxruntime.dll", "msvcp140.dll", "msvcp140_1.dll", "vcruntime140.dll", "vcruntime140_1.dll") {
  Copy-Item (Join-Path $repo "target\onnxruntime\$f") $stage
}

# yappr.exe is a windowed program: Start-Process -Wait is what waits for it and gives its exit code.
$check = Join-Path $Out "selfcheck-data"
$env:YAPPR_DATA_DIR = $check
$p = Start-Process -FilePath (Join-Path $stage "yappr.exe") -ArgumentList "--selfcheck" -Wait -PassThru
Remove-Item Env:YAPPR_DATA_DIR
if (Test-Path $check) { Remove-Item -Recurse -Force $check }
if ($p.ExitCode -ne 0) { throw "yappr.exe --selfcheck failed (exit $($p.ExitCode))" }

$zip = Join-Path $Out "yappr-windows-x64.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
$sha = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
Set-Content -NoNewline -Encoding ascii -Path "$zip.sha256" -Value "$sha  yappr-windows-x64.zip"
Write-Host "packaged $zip ($([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB) sha256 $sha"
