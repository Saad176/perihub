$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    cargo test --locked --all-targets
    if ($LASTEXITCODE -ne 0) { throw 'Regression tests failed.' }
    cargo build --locked --release --bin Devices
    if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
    $output = Join-Path $PSScriptRoot 'Latest build\Devices'
    New-Item -ItemType Directory -Force -Path $output | Out-Null
    Copy-Item -LiteralPath 'target\release\Devices.exe' -Destination $output -Force
    Write-Host "Portable executable ready in $output"
} finally {
    Pop-Location
}
