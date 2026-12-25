param(
    [string]$OutputPath = (Join-Path $PSScriptRoot 'Gesture Lab.html'),
    [string]$ThreeDir,
    [string]$Capture
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$OutputPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputPath)
if ($Capture) {
    $Capture = (Resolve-Path -LiteralPath $Capture).ProviderPath
    if (-not [IO.File]::Exists($Capture)) {
        throw "Expected a capture file at $Capture"
    }
}

$template = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'viewer.html'))
$rig = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'rig.js'))
$markers = '/\*__(THREE|RIG|DATA)__\*/'
$slots = [regex]::Matches($template, $markers)
foreach ($key in 'THREE', 'RIG', 'DATA') {
    if (@($slots | Where-Object { $_.Groups[1].Value -eq $key }).Count -ne 1) {
        throw "Expected exactly one /*__$($key)__*/ in viewer.html"
    }
}

if (-not $ThreeDir) {
    $version = '0.160.1'
    $cache = Join-Path ([IO.Path]::GetTempPath()) "6sex-gesture-lab\three-$version"
    $ThreeDir = Join-Path $cache 'node_modules\three'
    if (-not [IO.File]::Exists((Join-Path $ThreeDir 'build\three.min.js')) -or
        -not [IO.File]::Exists((Join-Path $ThreeDir 'LICENSE'))) {
        [void][IO.Directory]::CreateDirectory($cache)
        & npm.cmd install --prefix $cache --ignore-scripts --no-save --no-audit --no-fund --package-lock=false "three@$version"
        if ($LASTEXITCODE -ne 0) {
            throw "Could not install three@$version. Use -ThreeDir to provide an installed copy."
        }
    }
}
$ThreeDir = (Resolve-Path -LiteralPath $ThreeDir).ProviderPath
$three = [IO.File]::ReadAllText((Join-Path $ThreeDir 'build\three.min.js'))
$license = [IO.File]::ReadAllText((Join-Path $ThreeDir 'LICENSE')).Replace('*/', '* /')

$previousOut = $env:SIXSEX_GESTURE_LAB_OUT
$previousCapture = $env:SIXSEX_GESTURE_LAB_CAPTURE
$jsonPath = Join-Path ([IO.Path]::GetTempPath()) ("gesture-" + [guid]::NewGuid().ToString('N') + '.json')
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..\..')
try {
    $env:SIXSEX_GESTURE_LAB_OUT = $jsonPath
    $env:SIXSEX_GESTURE_LAB_CAPTURE = if ($Capture) { $Capture } else { $null }
    & cargo test --offline --manifest-path mods/intimacy/Cargo.toml --lib spank::lab::export_preview
    if ($LASTEXITCODE -ne 0) {
        throw "Gesture export failed with exit code $LASTEXITCODE"
    }
    if (-not [IO.File]::Exists($jsonPath) -or (Get-Item -LiteralPath $jsonPath).Length -eq 0) {
        throw 'The preview test produced no JSON. Check that spank::lab::export_preview ran.'
    }
    $data = [IO.File]::ReadAllText($jsonPath)
} finally {
    Pop-Location
    $env:SIXSEX_GESTURE_LAB_OUT = $previousOut
    $env:SIXSEX_GESTURE_LAB_CAPTURE = $previousCapture
    [IO.File]::Delete($jsonPath)
}

$parts = @{
    THREE = "/*!`n$license`n*/`n$three`n"
    RIG = "$rig`n"
    DATA = $data
}
# Replace in one pass so strings in a capture cannot become template markers.
$html = [regex]::Replace($template, $markers, {
    param($slot)
    $parts[$slot.Groups[1].Value] -ireplace '<(?=/script)', '<\'
})
[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($OutputPath))
[IO.File]::WriteAllText($OutputPath, $html, [Text.UTF8Encoding]::new($false))
Write-Output $OutputPath
