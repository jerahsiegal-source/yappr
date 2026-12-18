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
    rustc --edition 2021 -C target-feature=+crt-static -C opt-level=s -C strip=debuginfo -C link-arg=/Brepro packaging/launcher.rs -o "$stage\launcher.exe"
    if ($LASTEXITCODE) { throw 'Launcher build failed' }
    # The launcher also runs alone at the installation root.
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $crt = Get-Item "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (!$crt) { throw 'Missing Visual C++ x64 redistributable directory' }
    foreach ($dll in 'vcruntime140','vcruntime140_1','msvcp140','msvcp140_1') {
        Copy-Item "$($crt.FullName)\$dll.dll" $stage
    }
    # Pin the CPU runtime and ship its license and native dependency notices together.
    $ort = 'onnxruntime-win-x64-1.32.0'
    $cache = "$bin\$ort.zip"
    if (!(Test-Path $cache)) {
        curl.exe -fsSL --proto '=https' --max-time 300 "https://github.com/microsoft/onnxruntime/releases/download/v1.32.0/$ort.zip" -o "$cache.part"
        if ($LASTEXITCODE) { throw 'Cannot download ONNX Runtime' }
        Move-Item -LiteralPath "$cache.part" -Destination $cache
    }
    if ((Get-FileHash $cache).Hash -ne 'aaa1d04fcf86bd31e84b90bc0cbde80e632bd0720dcc5d8ba05c4fe45c09d127') {
        throw 'ONNX Runtime checksum mismatch'
    }
    # Avoid unpacking the SDK, import libraries and large debug symbols.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $runtime = [IO.Compression.ZipFile]::OpenRead($cache)
    try {
        foreach ($item in 'lib/onnxruntime.dll','lib/onnxruntime_providers_shared.dll','LICENSE','ThirdPartyNotices.txt') {
            $entry = $runtime.GetEntry("$ort/$item")
            if (!$entry) { throw "Missing ONNX Runtime entry $item" }
            $name = switch ($item) {
                'LICENSE' { 'ONNX-LICENSE.txt' }
                'ThirdPartyNotices.txt' { 'ONNX-ThirdPartyNotices.txt' }
                default { $entry.Name }
            }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, "$stage\$name")
        }
    } finally { $runtime.Dispose() }
    # Audit the separately installed speech DLL from the same pinned MSI.
    # Keep installer variables local and never include the extracted tree in the ZIP.
    $installer = "$PSScriptRoot\..\install.ps1"
    & {
        . $installer
        Install-Speech "$stage-check"
    }
    & "$PSScriptRoot\check-imports.ps1" -Directory $stage -Speech "$stage-check\espeak-ng.dll" | Out-Host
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
