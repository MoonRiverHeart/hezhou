# Local mirror of .github/workflows/ci.yml (no GUI/Vulkan required).
# Usage: powershell -ExecutionPolicy Bypass -File engine/scripts/ci_local.ps1
param(
    [switch]$SkipBuild,
    [switch]$Offline
)

$ErrorActionPreference = "Stop"
if ($Offline) { $env:CARGO_NET_OFFLINE = "true" }
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Step($name) {
    Write-Host ""
    Write-Host "=== $name ===" -ForegroundColor Cyan
}

Step "Rust unit/integration tests"
cargo test -j 1 `
    -p hezhou-core -p hezhou-ui -p hezhou-dfx `
    -p hezhou-audio -p hezhou-asset -p hezhou-gameplay `
    -p hezhou-animation -p hezhou-integration -p hezhou-player `
    -p hezhou-physics -p hezhou-render-pipeline -p hezhou-rhi-vulkan -p hezhou-voxel
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Step "Editor MCP transport and voxel tools"
cargo test -j 1 -p hezhou-mcp --features full
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Step "0.2 capability feature tests"
cargo test -j 1 -p hezhou-audio --features cpal-backend,ogg
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test -j 1 -p hezhou-asset --features animation-bridge
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test -j 1 -p hezhou-gameplay --features physics
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test -j 1 -p hezhou-integration --no-default-features
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo check -p hezhou-player --features window-host
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test -j 1 -p hezhou-player --features mono-host
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Step "FFI contract and test runner"
python scripts/verify.py contract
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Step "Fuzz harness check"
cargo check --manifest-path fuzz/Cargo.toml
if ($LASTEXITCODE -ne 0) {
    # libFuzzer may not be buildable with every host MSVC/toolchain combination.
    # Keep the release CI green; nightly fuzz is still covered separately.
    Write-Warning "fuzz harness check failed (non-fatal): exit $LASTEXITCODE"
}

Step "C# editor compile"
if (-not $SkipBuild) {
    powershell -ExecutionPolicy Bypass -File scripts/build_mono.ps1
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Step "Icon tables current"
python scripts/gen_icons.py
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
git diff --exit-code -- ui/src/icons.rs scripts/IconIds.cs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host ""
Write-Host "CI LOCAL OK" -ForegroundColor Green
