# Package an already-built native executable. No publishing or credentials.
[CmdletBinding()]
param([string]$Version = '0.1.0')
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a semantic version (x.y.z).' }
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target\release\pulse.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Build Pulse in release mode first.' }
$info = Get-Item -LiteralPath $exe
if ($info.Length -gt 3MB) { throw 'Executable exceeds the 3 MiB size budget.' }
if ($info.VersionInfo.ProductVersion -ne $Version) { throw "Executable version $($info.VersionInfo.ProductVersion) differs from package version $Version." }
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
$archive = Join-Path $dist "Pulse-v$Version-windows-x64.zip"
Compress-Archive -LiteralPath $exe -DestinationPath $archive -Force
$zipHash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
$exeHash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
@("$zipHash  $(Split-Path -Leaf $archive)","$exeHash  pulse.exe") | Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
Write-Output "Prepared $archive and SHA256SUMS.txt"
