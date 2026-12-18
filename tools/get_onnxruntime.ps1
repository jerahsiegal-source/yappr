# Puts the official ONNX Runtime (Microsoft, CPU only) in target\onnxruntime, where builds, tests and tools\package.ps1
# find it. Runs once: an existing copy with the right checksum is kept.
#
#   powershell -ExecutionPolicy Bypass -File tools\get_onnxruntime.ps1
#
# It is a file next to yappr.exe instead of part of it because antivirus programs read the whole exe at every start:
# with the runtime inside, Yappr took half a second longer to start. The C++ runtime files it needs come along,
# since a new PC may not have them.
$ErrorActionPreference = "Stop"
$version = "1.32.0"
$zipSha = "aaa1d04fcf86bd31e84b90bc0cbde80e632bd0720dcc5d8ba05c4fe45c09d127"
$dir = Join-Path (Split-Path -Parent $PSScriptRoot) "target\onnxruntime"
$stamp = Join-Path $dir "version.txt"
if ((Test-Path $stamp) -and (Get-Content $stamp) -eq $version -and (Test-Path (Join-Path $dir "onnxruntime.dll"))) { Write-Host "ONNX Runtime $version is here"; exit 0 }
New-Item -ItemType Directory -Force $dir | Out-Null

$zip = Join-Path $dir "download.zip"
$ProgressPreference = "SilentlyContinue"  # the progress bar makes Windows PowerShell's download many times slower
Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/microsoft/onnxruntime/releases/download/v$version/onnxruntime-win-x64-$version.zip" -OutFile $zip
if ((Get-FileHash $zip -Algorithm SHA256).Hash.ToLower() -ne $zipSha) { Remove-Item $zip; throw "The ONNX Runtime download doesn't match its checksum." }
Add-Type -AssemblyName System.IO.Compression.FileSystem
$z = [IO.Compression.ZipFile]::OpenRead($zip)
try {
  $e = $z.Entries | Where-Object { $_.FullName -like "*/lib/onnxruntime.dll" } | Select-Object -First 1
  [IO.Compression.ZipFileExtensions]::ExtractToFile($e, (Join-Path $dir "onnxruntime.dll"), $true)
} finally { $z.Dispose() }
Remove-Item $zip

# Microsoft's redistributable C++ runtime, from Visual Studio
$crt = Get-ChildItem "${env:ProgramFiles}\Microsoft Visual Studio", "${env:ProgramFiles(x86)}\Microsoft Visual Studio" -Directory -ErrorAction SilentlyContinue |
  ForEach-Object { Get-Item (Join-Path $_.FullName "*\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT") -ErrorAction SilentlyContinue } |
  Sort-Object { [version]($_.Parent.Parent.Name) } | Select-Object -Last 1
if (-not $crt) { throw "Visual Studio's C++ redistributable files aren't on this PC (needed to build Yappr)." }
foreach ($f in "msvcp140.dll", "msvcp140_1.dll", "vcruntime140.dll", "vcruntime140_1.dll") { Copy-Item (Join-Path $crt.FullName $f) $dir -Force }
foreach ($f in Get-ChildItem $dir -Filter *.dll) {
  $s = Get-AuthenticodeSignature $f.FullName
  if ($s.Status -ne "Valid" -or $s.SignerCertificate.Subject -notmatch "O=Microsoft Corporation") { throw "$($f.Name) isn't signed by Microsoft." }
}
Set-Content $stamp $version
Write-Host "ONNX Runtime $version and $($crt.Name) are in $dir"
