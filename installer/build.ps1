# Builds dist\RotMaxxing-<version>-x64.msi and dist\RotMaxxing-x64.msi from a release build.
# Needs the WiX Toolset 5 .NET tool with its UI and Util extensions:
#   dotnet tool install --global wix --version 5.0.2
#   wix extension add -g WixToolset.UI.wixext/5.0.2 WixToolset.Util.wixext/5.0.2
# Native tools write progress to stderr, so failures are caught by exit code.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }

$uiDir = Join-Path $root 'ui'
Push-Location $uiDir
try {
    $nodeMods = Join-Path $uiDir 'node_modules'
    $lockFile = Join-Path $uiDir 'package-lock.json'
    $needCi = (-not (Test-Path $nodeMods)) -or ((Get-Item $lockFile).LastWriteTimeUtc -gt (Get-Item $nodeMods).LastWriteTimeUtc)
    if ($needCi) {
        npm ci
        if ($LASTEXITCODE) { throw 'npm ci failed' }
    }
    npm run typecheck
    if ($LASTEXITCODE) { throw 'ui typecheck failed' }
    npm run build
    if ($LASTEXITCODE) { throw 'ui build failed' }
} finally { Pop-Location }

Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE) { throw 'cargo build failed' }
} finally { Pop-Location }

$exe = Join-Path $target 'release\rotmaxxing.exe'
$cargoToml = Get-Content (Join-Path $root 'Cargo.toml') -Raw
if ($cargoToml -notmatch '(?ms)\[package\].*?^version\s*=\s*"([^"]+)"') {
    throw 'Could not extract [package] version from Cargo.toml'
}
$version = $Matches[1]
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null

# The license page needs RTF: wrap LICENSE in a minimal RTF document.
$rtf = Join-Path $env:TEMP "rotmaxxing-license-$PID.rtf"
try {
    $text = (Get-Content (Join-Path $root 'LICENSE') -Raw) -replace '\\', '\\' -replace '\{', '\{' -replace '\}', '\}' -replace "`r?`n", "\par`n"
    Set-Content -Path $rtf -Encoding ascii -Value "{\rtf1\ansi\deff0{\fonttbl{\f0 Segoe UI;}}\fs18 $text}"

    $msi = Join-Path $dist "RotMaxxing-$version-x64.msi"
    wix build (Join-Path $PSScriptRoot 'RotMaxxing.wxs') -arch x64 `
        -ext WixToolset.UI.wixext -ext WixToolset.Util.wixext `
        -d "Version=$version" -d "ExePath=$exe" -d "LicenseRtf=$rtf" `
        -o $msi
    if ($LASTEXITCODE) { throw 'wix build failed' }
    Remove-Item (Join-Path $dist "RotMaxxing-$version-x64.wixpdb") -ErrorAction SilentlyContinue

    # Also copy under the stable release asset name expected by src/update.rs.
    $stableMsi = Join-Path $dist 'RotMaxxing-x64.msi'
    Copy-Item -Force $msi $stableMsi
    "built $msi and $stableMsi"
} finally {
    Remove-Item $rtf -ErrorAction SilentlyContinue
}
