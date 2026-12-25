param(
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$ManagerVersion
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:SIXSEX_RELEASE_DIR = (New-Item -ItemType Directory -Force -Path dist).FullName
Copy-Item built/Mandy-Areola-Patcher.exe,built/Pester-UI-Patcher.exe dist/

$package = @(
    'tools/make-release.py', '--universal', '--hook-kit', 'vicehook.zip',
    '--loader', 'built/xinput1_4.dll', '--payload', 'built/sixsex_mods.dll',
    '--radio-tools', 'mods/custom-radio/tools', '--intimacy-packs', 'mods/intimacy/packs',
    '--body-presets', 'mods/vi-body/starter-presets', '--emote-poses', 'mods/lucia-emotes/poses',
    '--preset-installer', 'built/VI-Body-Preset-Installer.exe', '--patch-notes', 'PATCH-NOTES.md',
    '--version', $Version, '--out', 'dist'
)
foreach ($plugin in 'custom_radio','chainsaw','vi_body','car_wardrobe','lucia_emotes','salon_plus') {
    $package += @('--plugin', "built/$plugin.dll")
}

# Embed the package digest before computing the manager's own digest.
python @package
$embedded = Get-Content dist/catalog.json -Raw | ConvertFrom-Json
cargo build --locked --release --manifest-path manager/Cargo.toml
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'manager/target' }
Copy-Item "$target/release/sixsex-mod-manager.exe" dist/6sex-Mod-Manager.exe
python @package --manager dist/6sex-Mod-Manager.exe --manager-version $ManagerVersion
$catalog = Get-Content dist/catalog.json -Raw | ConvertFrom-Json
if ($embedded.universal.sha256 -ne $catalog.universal.sha256) { throw 'Package changed after embedding' }
foreach ($entry in $catalog.universal,$catalog.manager) {
    if ((Get-FileHash -LiteralPath "dist/$($entry.file)").Hash -ne $entry.sha256) {
        throw "Catalog mismatch for $($entry.file)"
    }
}
cargo test --locked --manifest-path manager/Cargo.toml install_packaged_visf_update -- --ignored
