# Builds Overflow Warning and packs release\OverflowWarning-v<version>.zip:
#   OverflowWarning.exe, dll\libGLESv2.dll, dll\libEGL.dll, README-사용법.txt, LICENSE-NOTICES.txt
# Usage: powershell -ExecutionPolicy Bypass -File make-release.ps1 [-DllDir D:\GameRunner\angle\dist]
param([string]$DllDir = 'D:\GameRunner\angle\dist')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value
Write-Host "Overflow Warning v$version"

& cargo build --release -j 2
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

$stage = Join-Path $root 'release\stage'
$zip = Join-Path $root "release\OverflowWarning-v$version.zip"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage 'dll') | Out-Null

Copy-Item (Join-Path $root 'target\release\OverflowWarning.exe') $stage
foreach ($f in 'libGLESv2.dll', 'libEGL.dll') {
    $src = Join-Path $DllDir $f
    if (-not (Test-Path $src)) { throw "missing $src" }
    Copy-Item $src (Join-Path $stage 'dll')
}
Copy-Item (Join-Path $root 'docs\README-사용법.txt') $stage
Copy-Item (Join-Path $root 'docs\LICENSE-NOTICES.txt') $stage

if (Test-Path $zip) { Remove-Item $zip -Force }
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
# Entries are added one by one with '/' separators (Windows PowerShell's CreateFromDirectory writes
# '\'); UTF-8 names keep README-사용법.txt readable in Explorer.
$archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create,
    [System.Text.Encoding]::UTF8)
try {
    Get-ChildItem $stage -Recurse -File | ForEach-Object {
        $name = $_.FullName.Substring($stage.Length + 1).Replace('\', '/')
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $_.FullName, $name,
            [System.IO.Compression.CompressionLevel]::Optimal)
    }
} finally { $archive.Dispose() }
Remove-Item $stage -Recurse -Force

$z = [System.IO.Compression.ZipFile]::OpenRead($zip)
try { $z.Entries | ForEach-Object { '{0,12:N0}  {1}' -f $_.Length, $_.FullName } } finally { $z.Dispose() }
Write-Host ("-> {0} ({1:N1} MB)" -f $zip, ((Get-Item $zip).Length / 1MB))
