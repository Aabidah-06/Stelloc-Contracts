[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"
$seedPattern = '(?<![A-Z2-7])' + 'S' + '[A-Z2-7]{55}(?![A-Z2-7])'
$privateKeyBlockPattern = 'BEGIN ' + 'PRIVATE KEY'
$findings = [System.Collections.Generic.List[string]]::new()

$trackedFiles = @(git ls-files)
if ($LASTEXITCODE -ne 0) {
    throw "Unable to enumerate tracked files."
}

foreach ($relativePath in $trackedFiles) {
    if (-not (Test-Path -LiteralPath $relativePath -PathType Leaf)) {
        continue
    }

    $lineNumber = 0
    foreach ($line in [System.IO.File]::ReadLines((Resolve-Path -LiteralPath $relativePath))) {
        $lineNumber += 1
        if ($line -match $seedPattern -or $line -match $privateKeyBlockPattern) {
            $findings.Add("${relativePath}:${lineNumber}")
        }
    }
}

if ($findings.Count -gt 0) {
    $locations = $findings -join [Environment]::NewLine
    throw "Potential private key material found in tracked files:`n$locations"
}

Write-Output "Secret scan passed: no Stellar secret seeds or private-key blocks in tracked files."
