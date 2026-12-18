param([Parameter(Mandatory)][string]$Directory, [string]$Speech)
$ErrorActionPreference = 'Stop'
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$dump = Get-ChildItem "$vs\VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe" |
    Sort-Object FullName -Descending | Select-Object -First 1
if (!$dump) { throw 'MSVC x64 dumpbin is required' }

# Explicit Windows inbox dependencies only. A developer machine's System32
# often contains the redistributables, so existence there is insufficient.
$inbox = @(
    'advapi32','avrt','bcrypt','bcryptprimitives','cfgmgr32','combase','comctl32','comdlg32','crypt32',
    'd3d11','dcomp','dbghelp','dnsapi','dwmapi','dxgi','gdi32','imm32','iphlpapi',
    'kernel32','kernelbase','msvcrt','ncrypt','ntdll','ole32','oleaut32','opengl32',
    'powrprof','propsys','psapi','rpcrt4','secur32','setupapi','shell32','shlwapi',
    'user32','userenv','usp10','uxtheme','version','winhttp','wininet','winmm',
    'winspool.drv','wintrust','ws2_32','wtsapi32','ucrtbase','normaliz','shcore'
)
$files = @(Get-ChildItem -LiteralPath $Directory -Recurse -File | Where-Object Extension -In '.dll','.exe')
if ($Speech) { $files += Get-Item -LiteralPath $Speech }
if (!$files) { throw 'No PE files to check' }
foreach ($file in $files) {
    $lines = & $dump.FullName /nologo /dependents $file.FullName
    if ($LASTEXITCODE) { throw "dumpbin failed on $file" }
    $names = @($lines | ForEach-Object {
        if ($_ -match '^    (\S.*?\.\w+)\s*$') { $Matches[1] }
    })
    if (!$names) { throw "Could not read imports for $file" }
    foreach ($name in $names) {
        $kind = if ($name -match '^(api|ext)-ms-win-.*\.dll$' -or ($name -replace '\.dll$','') -in $inbox) {
            'Windows'
        } elseif ($file.Name -ne 'launcher.exe' -and (Test-Path -LiteralPath "$Directory\$name" -PathType Leaf)) {
            'local'
        } else {
            throw "Unresolved import $name in $file"
        }
        "$($file.Name) -> $name ($kind)"
    }
}
