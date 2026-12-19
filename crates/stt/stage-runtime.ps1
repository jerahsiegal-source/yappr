# Supply the unpacked official Windows x64 CPU onnxruntime 1.32.0 wheel.
param([Parameter(Mandatory)][string]$WheelRoot, [Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference = 'Stop'
$package = Join-Path $WheelRoot 'onnxruntime'
$dll = Join-Path $package 'capi/onnxruntime.dll'
if ((Get-FileHash -LiteralPath $dll).Hash -ne '443C0065FCDBA17618DDEF05050308F4B471893C5C7DA0337D6957C9073AD8A7') {
    throw 'Unexpected ONNX Runtime binary'
}
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
Copy-Item -LiteralPath $dll -Destination $Destination
foreach ($file in 'LICENSE','ThirdPartyNotices.txt') {
    Copy-Item -LiteralPath (Join-Path $package $file) -Destination (Join-Path $Destination "onnxruntime-$file")
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'LICENSE-onnx-asr') -Destination $Destination
