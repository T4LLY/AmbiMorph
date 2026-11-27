$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo build --locked -p reverb-plugin --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'VST3 build failed' }
    $source = Join-Path $root 'target/x86_64-pc-windows-msvc/release/reverb_plugin.dll'
    $bundle = Join-Path $root 'artifacts/AmbiMorph.vst3/Contents/x86_64-win'
    New-Item -ItemType Directory -Path $bundle -Force | Out-Null
    Copy-Item -LiteralPath $source -Destination (Join-Path $bundle 'AmbiMorph.vst3') -Force
    Write-Host (Join-Path $root 'artifacts/AmbiMorph.vst3')
} finally {
    Pop-Location
}
