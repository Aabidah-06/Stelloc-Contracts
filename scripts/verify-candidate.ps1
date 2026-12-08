# Quality gate for security feature branches. Deliberately separate from the
# frozen release manifest: source edits invalidate its previously reviewed WASM.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    & "$PSScriptRoot/assert-no-secrets.ps1"
    if ($LASTEXITCODE -ne 0) { throw "Secret check failed" }
    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw "Rust formatting failed" }
    cargo clippy --all-targets --all-features --locked -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "Clippy failed" }
    cargo test --locked
    if ($LASTEXITCODE -ne 0) { throw "Soroban test suite failed" }
    stellar contract build --locked
    if ($LASTEXITCODE -ne 0) { throw "Candidate Wasm build failed" }
    Write-Output "PASS: candidate code checks. This is NOT an independent security audit."
}
finally {
    Pop-Location
}
