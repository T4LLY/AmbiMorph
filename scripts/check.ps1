param([switch]$BootstrapLock)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
$results = [ordered]@{}
function Invoke-Check {
    param([string]$Name, [string]$Program, [string[]]$Arguments)
    Write-Host "`n=== $Name ==="
    try {
        if (-not (Get-Command $Program -ErrorAction SilentlyContinue)) {
            throw "$Program is not installed"
        }
        & $Program @Arguments
        $results[$Name] = [int]$LASTEXITCODE
    } catch {
        Write-Host $_ -ForegroundColor Red
        $results[$Name] = 1
    }
}
try {
    if ($BootstrapLock -and -not (Test-Path Cargo.lock)) {
        Invoke-Check 'lock bootstrap' 'cargo' @('generate-lockfile')
    }
    Invoke-Check 'fmt' 'cargo' @('fmt','--all','--','--check')
    Invoke-Check 'clippy' 'cargo' @('clippy','--locked','--workspace','--all-targets','--all-features','--','-D','warnings')
    Invoke-Check 'build' 'cargo' @('build','--locked','--workspace','--all-features')
    Invoke-Check 'test' 'cargo' @('test','--locked','--workspace','--all-features')
    Invoke-Check 'DSP-only' 'cargo' @('test','--locked','-p','reverb-core','-p','reverb-effects','-p','reverb-engine','-p','reverb-parameters','-p','reverb-presets','-p','reverb-benchmarks')
    Invoke-Check 'Hybrid-DSP' 'cargo' @('test','--locked','-p','reverb-convolution','-p','reverb-ir','-p','reverb-hybrid')
    Invoke-Check 'OpenSpec-Hybrid' 'openspec' @('validate','add-hybrid-convolution','--strict')
    Invoke-Check 'OpenSpec' 'openspec' @('validate','add-modular-reverb','--strict')
    Invoke-Check 'OpenSpec-Editor' 'openspec' @('validate','redesign-product-editor','--strict')
    Invoke-Check 'OpenSpec-Texture' 'openspec' @('validate','enhance-reverb-texture-processing','--strict')
    Invoke-Check 'OpenSpec-Renderer' 'openspec' @('validate','isolate-gui-renderer','--strict')
    Write-Host "`n=== Results ==="
    $results.GetEnumerator() | Format-Table -AutoSize
    if (@($results.Values | Where-Object { $_ -ne 0 }).Count -gt 0) { exit 1 }
    exit 0
} finally {
    Pop-Location
}
