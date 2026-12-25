param(
    [ValidateSet('core','plugins','body','manager')]
    [string]$Group
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

switch ($Group) {
    core {
        cargo test --locked --lib
        foreach ($crate in 'loader','mods/undress-wardrobe','mods/first-person','mods/classic-mode','mods/intimacy','payload') {
            cargo test --locked --lib --manifest-path "$crate/Cargo.toml"
        }
    }
    plugins {
        foreach ($plugin in 'custom-radio','chainsaw','car-wardrobe','lucia-emotes','salon-plus') {
            cargo test --locked --lib --manifest-path "mods/$plugin/Cargo.toml"
        }
    }
    body {
        cargo test --locked --manifest-path mods/vi-body/Cargo.toml --workspace
    }
    manager {
        foreach ($crate in 'tools/mandy-areola-patcher','tools/pester-ui-patcher','manager') {
            cargo test --locked --manifest-path "$crate/Cargo.toml"
        }
    }
}
