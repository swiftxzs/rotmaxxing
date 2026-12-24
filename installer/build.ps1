# Builds dist\RotMaxxing-<version>-x64.msi from a release build of the app.
# Needs the WiX Toolset 5 .NET tool with its UI and Util extensions:
#   dotnet tool install --global wix --version 5.0.2
#   wix extension add -g WixToolset.UI.wixext/5.0.2 WixToolset.Util.wixext/5.0.2
# Native tools write progress to stderr, so failures are caught by exit code.
$root = Split-Path $PSScriptRoot -Parent
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }

$uiDir = Join-Path $root 'ui'
Push-Location $uiDir
try {
    if (-not (Test-Path (Join-Path $uiDir 'node_modules'))) {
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
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null

# The license page needs RTF: wrap LICENSE in a minimal RTF document.
$rtf = Join-Path $env:TEMP 'rotmaxxing-license.rtf'
$text = (Get-Content (Join-Path $root 'LICENSE') -Raw) -replace '\\', '\\' -replace '\{', '\{' -replace '\}', '\}' -replace "`r?`n", "\par`n"
Set-Content -Path $rtf -Encoding ascii -Value "{\rtf1\ansi\deff0{\fonttbl{\f0 Segoe UI;}}\fs18 $text}"

$msi = Join-Path $dist "RotMaxxing-$version-x64.msi"
wix build (Join-Path $PSScriptRoot 'RotMaxxing.wxs') -arch x64 `
    -ext WixToolset.UI.wixext -ext WixToolset.Util.wixext `
    -d "Version=$version" -d "ExePath=$exe" -d "LicenseRtf=$rtf" `
    -o $msi
if ($LASTEXITCODE) { throw 'wix build failed' }
Remove-Item (Join-Path $dist "RotMaxxing-$version-x64.wixpdb") -ErrorAction SilentlyContinue
"built $msi"
