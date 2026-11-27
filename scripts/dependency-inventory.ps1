$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    New-Item -ItemType Directory -Path artifacts -Force | Out-Null
    $metadata = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    $metadata | Set-Content -Path artifacts/dependencies.json -Encoding utf8
    $packages = ($metadata | ConvertFrom-Json).packages
    $packages | Sort-Object name,version | Select-Object name,version,license,license_file,source | Export-Csv -Path artifacts/dependency-licenses.csv -NoTypeInformation -Encoding utf8
    Write-Host 'Inventory only: verify each resolved dependency and distribution obligations before release.'
} finally {
    Pop-Location
}
