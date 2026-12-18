$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed: $LASTEXITCODE" }

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item (Join-Path $root 'target\release\ime-shift.exe') (Join-Path $dist 'ime-shift.exe') -Force
$size = (Get-Item (Join-Path $dist 'ime-shift.exe')).Length
"built: $dist\ime-shift.exe ($size bytes)"
