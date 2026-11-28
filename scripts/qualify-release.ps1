param(
    [ValidateRange(1,30)][int]$MatrixSeconds = 1,
    [ValidateRange(1,3600)][int]$EnduranceSeconds = 60,
    [ValidateRange(6,120)][int]$QualitySeconds = 30,
    [ValidateRange(1,10)][int]$QualityRepeat = 3,
    [string]$ValidatorPath,
    [switch]$PackageCandidate
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$run = (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + [guid]::NewGuid().ToString('N').Substring(0,8)
$evidence = Join-Path $root "artifacts/qualification/$run"
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
$results = [ordered]@{}

function Invoke-Logged {
    param([string]$Name, [string]$Program, [string[]]$Arguments)
    Write-Host "`n=== $Name ==="
    $log = Join-Path $evidence "$Name.log"
    try {
        if (-not (Get-Command $Program -ErrorAction SilentlyContinue)) {
            throw "$Program is not installed"
        }
        # Preserve native stderr in the evidence without turning warnings into exceptions.
        $ErrorActionPreference = 'Continue'
        $PSNativeCommandUseErrorActionPreference = $false
        & $Program @Arguments 2>&1 | Tee-Object -FilePath $log
        $results[$Name] = [int]$LASTEXITCODE
    } catch {
        $_ | Out-String | Add-Content -Path $log
        $results[$Name] = 1
    }
}

Push-Location $root
try {
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"$').Matches[0].Groups[1].Value
    @(
        "version=$version"
        "utc=$([DateTime]::UtcNow.ToString('o'))"
        "os=$([System.Runtime.InteropServices.RuntimeInformation]::OSDescription)"
        "arch=$([System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture)"
        "cpu=$env:PROCESSOR_IDENTIFIER"
        "logical_processors=$([Environment]::ProcessorCount)"
        "matrix_seconds=$MatrixSeconds"
        "endurance_seconds=$EnduranceSeconds"
        "quality_seconds=$QualitySeconds"
        "quality_repeat=$QualityRepeat"
    ) | Set-Content -Path (Join-Path $evidence 'environment.txt') -Encoding utf8
    Invoke-Logged 'revision' 'git' @('rev-parse','HEAD')
    Invoke-Logged 'working-tree' 'git' @('status','--porcelain')
    Invoke-Logged 'rust-version' 'rustc' @('-Vv')
    Invoke-Logged 'cargo-version' 'cargo' @('-V')
    Invoke-Logged 'openspec-version' 'openspec' @('--version')
    Invoke-Logged 'checks' 'pwsh' @('-NoProfile','-File','scripts/check.ps1')
    Invoke-Logged 'matrix' 'cargo' @('run','--release','--locked','-p','reverb-benchmarks','--','--matrix',"--seconds=$MatrixSeconds")
    Invoke-Logged 'endurance' 'cargo' @('run','--release','--locked','-p','reverb-benchmarks','--','--endurance',"--seconds=$EnduranceSeconds")
    Invoke-Logged 'quality' 'cargo' @('run','--release','--locked','-p','reverb-benchmarks','--','--quality',"--quality-repeat=$QualityRepeat", "--quality-seconds=$QualitySeconds",'--quality-preset-burst')
    # The older quality CLI prints preparation/response failures instead of returning nonzero.
    if ($results['quality'] -eq 0 -and (Select-String -Path (Join-Path $evidence 'quality.log') -Pattern 'PREPARE ERROR|INVALID response|^# (FDN|Preset).*fault' -Quiet)) {
        $results['quality'] = 1
    }
    Invoke-Logged 'dependency-inventory' 'pwsh' @('-NoProfile','-File','scripts/dependency-inventory.ps1')
    if ($results['dependency-inventory'] -eq 0) {
        Copy-Item artifacts/dependencies.json,artifacts/dependency-licenses.csv -Destination $evidence
    }
    Invoke-Logged 'vst3-build' 'pwsh' @('-NoProfile','-File','scripts/build-vst3.ps1')
    $bundle = Join-Path $root 'artifacts/AmbiMorph.vst3'
    $binary = Join-Path $bundle 'Contents/x86_64-win/AmbiMorph.vst3'
    if ($results['vst3-build'] -eq 0) {
        if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
            $results['vst3-build'] = 1
        } else {
            # Stage exactly the file built by the existing build script, not
            # any stale files in its reusable output folder.
            $bundle = Join-Path $evidence 'test-bundle/AmbiMorph.vst3'
            $stagedBinaryDir = Join-Path $bundle 'Contents/x86_64-win'
            New-Item -ItemType Directory -Path $stagedBinaryDir -Force | Out-Null
            Copy-Item -LiteralPath $binary -Destination $stagedBinaryDir
            Get-FileHash -LiteralPath (Join-Path $stagedBinaryDir 'AmbiMorph.vst3') -Algorithm SHA256 | Format-List | Out-String | Set-Content (Join-Path $evidence 'binary-sha256.txt')
        }
    }
    if ($ValidatorPath -and $results['vst3-build'] -eq 0) {
        Invoke-Logged 'vst3-validator' $ValidatorPath @($bundle)
    } else {
        'NOT RUN: requires a supplied validator executable and successful build.' | Set-Content (Join-Path $evidence 'vst3-validator.log')
    }
    $failed = @($results.Values | Where-Object { $_ -ne 0 }).Count -gt 0
    if ($PackageCandidate -and -not $failed) {
        # Local candidate only. Do not upload this archive before the manual release gates.
        $stage = Join-Path $evidence 'candidate'
        New-Item -ItemType Directory -Path $stage | Out-Null
        Copy-Item -LiteralPath $bundle -Destination $stage -Recurse
        Copy-Item -LiteralPath @('LICENSE','README.md','docs/release-checklist.md') -Destination $stage
        Copy-Item -LiteralPath (Join-Path $evidence 'dependency-licenses.csv') -Destination $stage
        'LOCAL TEST CANDIDATE ONLY. DAW, acceptance and dependency redistribution gates are not certified.' | Set-Content (Join-Path $stage 'NOT-FOR-DISTRIBUTION.txt')
        $archive = Join-Path $evidence "AmbiMorph-$version-windows-x64-candidate.zip"
        Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive
        Get-FileHash -LiteralPath $archive -Algorithm SHA256 | Format-List | Out-String | Set-Content (Join-Path $evidence 'archive-sha256.txt')
    }
    $results | ConvertTo-Json | Set-Content (Join-Path $evidence 'exit-codes.json') -Encoding utf8
    $results.GetEnumerator() | Format-Table -AutoSize
    Write-Host "Evidence: $evidence"
    Write-Host 'No release approval: review acoustic results, overloads, DAW tests, licenses and all OpenSpec gates.'
    if ($failed) { exit 1 }
    exit 0
} finally {
    Pop-Location
}
