[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$ManifestPath)

$ErrorActionPreference = "Stop"
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$manifest = Get-Content -LiteralPath $ManifestPath -Raw | ConvertFrom-Json
$attestationPath = Join-Path $repositoryRoot "release/independent-audit-attestation.json"
$signaturePath = "$attestationPath.asc"

if (-not (Test-Path -LiteralPath $attestationPath) -or
    -not (Test-Path -LiteralPath $signaturePath)) {
    throw "NO-GO: a detached, independently signed audit attestation is required before Mainnet."
}

$record = Get-Content -LiteralPath $attestationPath -Raw | ConvertFrom-Json
if ($record.source_commit -cne $manifest.source_commit -or
    $record.wasm_sha256 -cne $manifest.wasm_sha256) {
    throw "NO-GO: independent audit targets a different source commit or Wasm SHA-256."
}
if ($record.independence_declared -cne $true -or
    [string]::IsNullOrWhiteSpace($record.reviewer) -or
    [string]::IsNullOrWhiteSpace($record.reviewer_public_key_fingerprint) -or
    [string]::IsNullOrWhiteSpace($record.report_url)) {
    throw "NO-GO: incomplete reviewer identity, independence declaration or signed report."
}
if ($null -eq $record.unresolved_critical -or
    $null -eq $record.unresolved_high) {
    throw "NO-GO: missing explicit audit findings counts."
}
if ([int]$record.unresolved_critical -ne 0 -or
    [int]$record.unresolved_high -ne 0) {
    throw "NO-GO: unresolved high or critical audit findings."
}
try {
    $report = [uri]$record.report_url
    if ($report.Scheme -cne "https") { throw "Audit report link must be HTTPS." }
}
catch {
    throw "NO-GO: invalid independent audit report URL."
}
$fingerprint = ([string]$record.reviewer_public_key_fingerprint).ToUpperInvariant()
if ($fingerprint -notmatch '^[A-F0-9]{40,64}$') {
    throw "NO-GO: invalid reviewer public-key fingerprint."
}
# gpg validates the exact attestation bytes. A release manager must also verify
# the fingerprint belongs to the declared independent reviewer out of band.
$signatureOutput = & gpg --status-fd 1 --verify $signaturePath $attestationPath 2>&1 | Out-String
if ($LASTEXITCODE -ne 0 -or
    $signatureOutput -notmatch "(?m)^\[GNUPG:\] VALIDSIG $fingerprint(?:\s|$)") {
    throw "NO-GO: invalid signature or signer fingerprint mismatch."
}
Write-Output "PASS: signature, source/Wasm target, reviewer declaration and findings gate match."
Write-Output "HUMAN GATE STILL REQUIRED: independently verify reviewer identity, key custody and scope."
