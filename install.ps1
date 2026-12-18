# Windows PowerShell 5.1. Standalone installer and bridge.
param([switch]$NoShortcut,[switch]$NoStart,[switch]$FromSource,
    [ValidateSet('releases','main','off')][string]$Channel,
    [string]$InstallDir = $env:YAPPR_INSTALL_DIR,
    [string]$PrepareBridge,[string]$ActivateBridge,[string]$Tag)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$utf8 = New-Object System.Text.UTF8Encoding($false)
$api = 'https://api.github.com/repos/jerahsiegal-source/yappr/releases'
$asset = 'yappr-windows-x64.zip'

function Write-Atomic($path,[string]$text) {
    $tmp = "$path.$([guid]::NewGuid()).tmp"
    [IO.File]::WriteAllText($tmp,$text,$utf8)
    if ([IO.File]::Exists($path)) { [IO.File]::Replace($tmp,$path,"$tmp.bak"); [IO.File]::Delete("$tmp.bak") }
    else { [IO.File]::Move($tmp,$path) }
}
function Get-Download([uri]$url,$path) {
    if ($url.IsFile -and $env:YAPPR_UPDATE_RELEASES_URL) { [IO.File]::Copy($url.LocalPath,$path); return }
    if ($url.Scheme -ne 'https' -and !($url.IsLoopback -and $env:YAPPR_UPDATE_RELEASES_URL)) { throw 'Unsafe download URL' }
    curl.exe --fail --silent --show-error --location --proto-redir '=https' --max-time 900 --retry 2 --output $path $url.AbsoluteUri
    if ($LASTEXITCODE) { throw "Download failed for $url" }
}
function Get-Release($version) {
    $url = if ($env:YAPPR_UPDATE_RELEASES_URL) { $env:YAPPR_UPDATE_RELEASES_URL } elseif ($version) { "$api/tags/$version" } else { "$api/latest" }
    if (([uri]$url).IsFile) { $r = Get-Content -LiteralPath ([uri]$url).LocalPath -Encoding UTF8 -Raw | ConvertFrom-Json }
    else {
        try { $r = Invoke-RestMethod $url -TimeoutSec 15 -UserAgent Yappr-updater }
        catch { if ($_.Exception.Response.StatusCode -eq 404) { return }; throw }
    }
    if ($version -and $r.tag_name -cne $version) { throw 'Release tag mismatch' }
    if ($r.tag_name -match '^v[0-9][0-9A-Za-z.+-]*$') { return $r }
}
function New-Version($root,$release,$source) {
    $id = [guid]::NewGuid().ToString('N')
    $dir = "$root\versions\$id"
    $work = "$root\staging\$id"
    New-Item -ItemType Directory -Force $work | Out-Null
    $zip = "$work\$asset"
    try {
        if ($source) {
            & "$source\packaging\build.ps1" -Output $work | Out-Host
        } else {
            foreach ($name in $asset,"$asset.sha256") {
                $file = @($release.assets | Where-Object name -eq $name)
                if ($file.Count -ne 1) { throw "Missing or duplicate asset $name" }
                Get-Download $file[0].browser_download_url "$work\$name"
            }
        }
        $hash = ((Get-Content "$zip.sha256" -Raw).Trim() -split '\s+')[0]
        if ($hash -notmatch '^[a-f0-9]{64}$' -or $hash -ne (Get-FileHash $zip).Hash) { throw 'SHA-256 mismatch' }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory($zip,$dir)
        foreach ($name in 'yappr.exe','launcher.exe') {
            if (!(Test-Path "$dir\$name" -PathType Leaf)) { throw "Package lacks $name" }
        }
        Write-Atomic "$dir\tag" $release.tag_name
        return $id
    } finally {
        foreach ($file in $zip,"$zip.sha256") { [IO.File]::Delete($file) }
    }
}
function Install-Models($root) {
    $hub = if ($env:HF_HUB_CACHE) { $env:HF_HUB_CACHE } elseif ($env:HF_HOME) { "$env:HF_HOME\hub" } else { "$HOME\.cache\huggingface\hub" }
    function Install-Snapshot($repo,$rev,$files) {
        $cache = "$hub\models--$($repo.Replace('/','--'))"
        foreach ($name in $files) {
            $dest = "$cache\snapshots\$rev\$name"
            if (Test-Path -LiteralPath $dest -PathType Leaf) { continue }
            New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
            $tmp = "$dest.$([guid]::NewGuid())"
            Get-Download "https://huggingface.co/$repo/resolve/$rev/$name" $tmp
            [IO.File]::Move($tmp,$dest)
        }
        New-Item -ItemType Directory -Force "$cache\refs" | Out-Null
        if (!(Test-Path "$cache\refs\main")) { Write-Atomic "$cache\refs\main" $rev }
    }
    Install-Snapshot istupakov/parakeet-tdt-0.6b-v2-onnx 0bbb45a3365852604aef28b538a8f066f4ccaa85 @('config.json','decoder_joint-model.int8.onnx','encoder-model.int8.onnx','vocab.txt')
    Install-Snapshot istupakov/silero-vad-onnx b3e3ee3cce4c11ceb63b1a0b229d916069c1ddf6 @('config.json','silero_vad.onnx')
    $voices = 'af_heart','af_bella','af_nicole','am_michael','am_fenrir','am_puck','bf_emma','bm_george' | ForEach-Object { "voices/$_.bin" }
    Install-Snapshot onnx-community/Kokoro-82M-v1.0-ONNX 1939ad2a8e416c0acfeecc08a694d14ef25f2231 (@('onnx/model_quantized.onnx') + $voices)
    Install-Speech $root
}
function Install-Speech($root) {
    if (!(Test-Path "$root\espeak-ng.dll") -or !(Test-Path "$root\espeak-ng-data\phontab")) {
        $work = "$root\staging\$([guid]::NewGuid())"
        New-Item -ItemType Directory -Force $work | Out-Null
        Get-Download https://github.com/espeak-ng/espeak-ng/releases/download/1.52.0/espeak-ng.msi "$work\speech.msi"
        if ((Get-FileHash "$work\speech.msi").Hash -ne '7F673C709EA5DD579D3B5EBB98688CC575328A6AB7438D2BC405B88CEDAEAFB9') { throw 'eSpeak SHA-256 mismatch' }
        # Windows Installer serializes administrative extraction with other MSI jobs.
        $until = [datetime]::UtcNow.AddSeconds(90)
        do {
            $proc = Start-Process msiexec.exe -ArgumentList ('/a "{0}\speech.msi" /qn TARGETDIR="{0}\expanded"' -f $work) -WindowStyle Hidden -PassThru -Wait
            if ($proc.ExitCode -ne 1618) { break }
            Start-Sleep -Seconds 3
        } while ([datetime]::UtcNow -lt $until)
        if ($proc.ExitCode) { throw "eSpeak extraction failed $($proc.ExitCode)" }
        $speech = "$work\expanded\eSpeak NG"
        Copy-Item "$speech\libespeak-ng.dll" "$root\espeak-ng.dll" -Force
        Copy-Item "$speech\espeak-ng-data" $root -Recurse -Force
    }
}
function Test-UnusedTree($dir) {
    if ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint) { return $false }
    foreach ($item in Get-ChildItem -LiteralPath $dir.FullName -Force) {
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { return $false }
        if ($item.PSIsContainer) {
            if (!(Test-UnusedTree $item)) { return $false }
        } else {
            [IO.File]::Open($item.FullName,'Open','Write','None').Dispose()
        }
    }
    return $true
}
function Enable-Version($root,$id,$channelName,$clone) {
    if ($id -notmatch '^[a-f0-9]{32}$') { throw 'Invalid version' }
    $exe = "$root\yappr.exe"
    $previous = if (Test-Path "$root\current.txt") { (Get-Content "$root\current.txt" -Raw).Trim() }
    $source = "$root\versions\$id\launcher.exe"
    if (!(Test-Path $exe) -or (Get-FileHash $source).Hash -ne (Get-FileHash $exe).Hash) {
        $tmp = "$exe.$([guid]::NewGuid()).tmp"
        [IO.File]::Copy($source,$tmp)
        try {
            for ($attempt=0; ; $attempt++) {
                try {
                    if ([IO.File]::Exists($exe)) { [IO.File]::Replace($tmp,$exe,"$tmp.bak") }
                    else { [IO.File]::Move($tmp,$exe) }
                    break
                } catch {
                    if ($attempt -ge 19) { throw }
                    Start-Sleep -Milliseconds 100
                }
            }
        } finally { [IO.File]::Delete($tmp); [IO.File]::Delete("$tmp.bak") }
    }
    if ($clone) { Write-Atomic "$root\source.txt" $clone }
    Write-Atomic "$root\.yappr-update" $channelName
    Write-Atomic "$root\current.txt" $id
    $versions = Get-Item -LiteralPath "$root\versions"
    if (!($versions.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        foreach ($dir in Get-ChildItem -Directory -LiteralPath $versions.FullName) {
            if ($dir.Name -notmatch '^[a-f0-9]{32}$' -or $dir.Name -in $id,$previous) { continue }
            try {
                if ($dir.Parent.FullName -eq $versions.FullName -and (Test-UnusedTree $dir) -and
                    (Get-Content "$root\current.txt" -Raw).Trim() -eq $id) {
                    Remove-Item -LiteralPath $dir.FullName -Recurse -Force
                }
            } catch { Write-Verbose "Keeping unavailable version $($dir.Name)" }
        }
    }
    if (!$NoShortcut) {
        $menu = if ($env:YAPPR_START_MENU) { $env:YAPPR_START_MENU } else { [Environment]::GetFolderPath('Programs') }
        New-Item -ItemType Directory -Force $menu | Out-Null
        $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut("$menu\Yappr.lnk")
        $shortcut.TargetPath = $exe
        $shortcut.WorkingDirectory = $root
        $shortcut.Arguments = ''
        $shortcut.IconLocation = "$exe,0"
        $shortcut.Description = "Yappr - hotkey dictation, read-aloud and meeting notes"
        $shortcut.Save()
        [IO.File]::Delete("$menu\Murmur.lnk")
    }
    if ($env:YAPPR_RUN_FILE) {
        if (Test-Path $env:YAPPR_RUN_FILE) { Write-Atomic $env:YAPPR_RUN_FILE ('"'+$exe+'"') }
    } else {
        $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
        $run = Get-ItemProperty $key -ErrorAction SilentlyContinue
        if ($run.Yappr -or $run.Murmur) {
            Set-ItemProperty $key Yappr ('"'+$exe+'"')
            if ($run.Murmur) { Remove-ItemProperty $key Murmur }
        }
    }
}
if ($MyInvocation.InvocationName -eq '.') { return }
if (!$InstallDir) { $InstallDir = "$env:LOCALAPPDATA\Programs\Yappr" }
$InstallDir = [IO.Path]::GetFullPath($InstallDir)
if (!$Channel) {
    foreach ($file in "$InstallDir\.yappr-update","$PSScriptRoot\.yappr-update") {
        if (Test-Path $file) { $Channel = (Get-Content $file -Raw).Trim(); break }
    }
    if (!$Channel -and (Test-Path "$PSScriptRoot\.git") -and (Get-Command git -ErrorAction SilentlyContinue)) {
        $hooks = git -C $PSScriptRoot config --get core.hooksPath
        $other = git -C $PSScriptRoot for-each-ref '--format=%(refname)' refs/heads | Where-Object { $_ -ne 'refs/heads/main' }
        if ($hooks -or $other) {
            $Channel = 'off'
            Write-Host 'This looks like a development folder, so automatic updates are off here. -Channel releases turns them on.'
        }
    }
    if (!$Channel) { $Channel = 'releases' }
}
$clone = if (($FromSource -or $Channel -eq 'main' -or $ActivateBridge) -and (Test-Path "$PSScriptRoot\.git")) { $PSScriptRoot }
if ($ActivateBridge) { Enable-Version $InstallDir $ActivateBridge $Channel $clone; return }
if ($FromSource) {
    $id = New-Version $InstallDir $null $PSScriptRoot
} else {
    $release = Get-Release $Tag
    if (!$release) { throw 'No published release' }
    $id = New-Version $InstallDir $release $null
}
Install-Models $InstallDir
$dir = "$InstallDir\versions\$id"
$check = Start-Process "$dir\yappr.exe" -ArgumentList '--selfcheck' -WorkingDirectory $dir -PassThru -WindowStyle Hidden
if (!$check.WaitForExit(120000)) { $check.Kill(); throw 'Self-check timed out' }
if ($check.ExitCode) { throw 'Self-check failed' }
if ($PrepareBridge) { Write-Atomic $PrepareBridge $id; return }
Enable-Version $InstallDir $id $Channel $clone
Write-Host "Yappr installed in $InstallDir ($Channel)"
if (!$NoStart) { Start-Process "$InstallDir\yappr.exe" -WindowStyle Hidden }
