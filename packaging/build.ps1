param([string]$Output = "$PSScriptRoot\..\dist")
$ErrorActionPreference = 'Stop'
Push-Location "$PSScriptRoot\.."
try {
    $env:RUSTFLAGS = "$env:RUSTFLAGS -C link-arg=/Brepro"
    cargo build --release --locked -p yappr
    if ($LASTEXITCODE) { throw 'Release build failed' }
    $meta = cargo metadata --locked --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Missing cargo metadata' }
    $bin = "$($meta.target_directory)\release"
    $stage = "$bin\package-$([guid]::NewGuid().ToString('N'))"
    New-Item -ItemType Directory -Force $stage,$Output | Out-Null
    cargo build --locked --release --manifest-path packaging/native/Cargo.toml --target-dir "$bin\update-tools" --bin update-assets
    if ($LASTEXITCODE) { throw 'Asset tool build failed' }
    Copy-Item "$bin\yappr.exe","$bin\update-tools\release\update-assets.exe",LICENSE $stage
    rustc --edition 2021 -C opt-level=s -C strip=debuginfo -C link-arg=/Brepro packaging/launcher.rs -o "$stage\launcher.exe"
    if ($LASTEXITCODE) { throw 'Launcher build failed' }
    Copy-Item "$bin\*.dll" $stage
    # Pin the CPU runtime and ship its license and native dependency notices together.
    $ort = 'onnxruntime-win-x64-1.24.4'
    $cache = "$bin\$ort.zip"
    if (!(Test-Path $cache)) {
        curl.exe -fsSL --proto '=https' --max-time 300 "https://github.com/microsoft/onnxruntime/releases/download/v1.24.4/$ort.zip" -o "$cache.part"
        if ($LASTEXITCODE) { throw 'Cannot download ONNX Runtime' }
        Move-Item -LiteralPath "$cache.part" -Destination $cache
    }
    if ((Get-FileHash $cache).Hash -ne 'D2319FDDFB6EA4DB99CCC4B60C85C517BCD855721F5DAA6A06D40D7CB2EE2357') {
        throw 'ONNX Runtime checksum mismatch'
    }
    Expand-Archive -LiteralPath $cache -DestinationPath $bin -Force
    Copy-Item "$bin\$ort\lib\*.dll" $stage -Force
    Copy-Item "$bin\$ort\LICENSE" "$stage\ONNX-LICENSE.txt"
    Copy-Item "$bin\$ort\ThirdPartyNotices.txt" "$stage\ONNX-ThirdPartyNotices.txt"
    foreach ($folder in 'web','assets') {
        if (Test-Path "yappr\$folder") {
            New-Item -ItemType Directory "$stage\$folder" | Out-Null
            Copy-Item "yappr\$folder\*" "$stage\$folder" -Include *.js,*.html,*.css,*.ico,*.png,*.svg
        }
    }
    $tools = cargo metadata --locked --manifest-path packaging/native/Cargo.toml --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Missing update tool metadata' }
    $notices = foreach ($pkg in (($meta.packages + $tools.packages) | Sort-Object name,version -Unique)) {
        "$($pkg.name) $($pkg.version) $($pkg.license) $($pkg.repository)"
        Get-ChildItem (Split-Path $pkg.manifest_path) -File | Where-Object Name -Match '^(LICENSE|COPYING|NOTICE)' | ForEach-Object { Get-Content $_.FullName -Raw -Encoding UTF8 }
    }
    @('Separately downloaded: Kokoro (Apache-2.0), Parakeet TDT (CC-BY-4.0), Silero VAD (MIT), eSpeak NG (GPL-3.0, https://github.com/espeak-ng/espeak-ng/tree/1.52.0).','ONNX Runtime (MIT) https://github.com/microsoft/onnxruntime') + $notices | Set-Content "$stage\THIRD-PARTY.txt" -Encoding UTF8
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = Join-Path (Resolve-Path $Output) 'yappr-windows-x64.zip'
    if (Test-Path $zip) { Remove-Item -LiteralPath $zip }
    $archive = [IO.Compression.ZipFile]::Open($zip,'Create')
    try {
        Get-ChildItem $stage -Recurse -File -Exclude *.pdb | Sort-Object FullName | ForEach-Object {
            $name = $_.FullName.Substring($stage.Length+1).Replace('\','/')
            $_.LastWriteTime = [datetime]'2000-01-01T00:00:00'
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$_.FullName,$name)
        }
    } finally { $archive.Dispose() }
    (Get-FileHash $zip).Hash | Set-Content "$zip.sha256" -Encoding ascii
    Write-Host "Created $zip"
} finally { Pop-Location }
