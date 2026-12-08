# Quality assurance for a mutable contributor PR. This deliberately does NOT
# assert an artifact hash or impersonate the independent-review Mainnet gate.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    & "$PSScriptRoot/assert-no-secrets.ps1"
    if ($LASTEXITCODE -ne 0) { throw "Secret scan failed" }

    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw "Rust formatting failed" }

    cargo clippy --all-targets --all-features --locked -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "Clippy failed" }

    cargo test --locked
    if ($LASTEXITCODE -ne 0) { throw "Soroban tests failed" }

    stellar contract build --locked
    if ($LASTEXITCODE -ne 0) { throw "Wasm build failed" }

    Write-Output "PASS: mutable Testnet candidate. Independent Mainnet audit remains required."
}
finally {
    Pop-Location
}
