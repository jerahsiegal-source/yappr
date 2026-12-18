# Exercise the shipped installer against the pinned snapshots already on disk.
$ErrorActionPreference = 'Stop'
$installed = (Resolve-Path "$PWD\target\install").Path
. "$PSScriptRoot\..\install.ps1" -InstallDir $installed -Channel off -NoStart
$env:HF_HUB_CACHE = "$PWD\target\h$([guid]::NewGuid().ToString().Substring(0,6))"
$script:count = 0
$script:bytes = 0L
$script:fail = $true
function Get-Download($url,$dest) {
    if ($url -notmatch '^https://huggingface.co/([^/]+/[^/]+)/resolve/([a-f0-9]{40})/(.+)$') { throw 'Unexpected model source' }
    if ($script:fail) { throw 'Fixture transport failure' }
    $repo = $Matches[1].Replace('/','--')
    $name = $Matches[3]
    $source = "$HOME\.cache\huggingface\hub\models--$repo\snapshots\$($Matches[2])\$name"
    Copy-Item -LiteralPath $source -Destination $dest
    $size = (Get-Item -LiteralPath $dest).Length
    if (!$size) { throw 'empty download' }
    $script:bytes += $size
    $script:count++
    Write-Output "$name $size"
}
try { Install-Models $installed; throw 'Failure swallowed' }
catch {
    if ($_.Exception.Message -ne 'Fixture transport failure') { throw }
    Write-Output 'PASS transport failure propagated'
}
$script:fail = $false
Install-Models $installed
if ($script:count -ne 15) { throw "Expected 15 files, got $script:count" }
Write-Output "PASS empty cache $script:count files, $script:bytes bytes"
$script:fail = $true
Install-Models $installed
Write-Output 'PASS second install no more downloads'
