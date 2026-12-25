//! Undress (dedicated CLOTHES tab in the loadout wheel), Character Swap (play Lucia as herself,
//! Mandy, or Vicki), and the Safehouse Wardrobe `"Mandy and Vicki"` mix-and-match tab.

pub mod swap;
pub mod undress;
pub mod undress_log;
pub mod wardrobe;

/// Installs Undress, Character Swap, and the Mandy & Vicki Safehouse Wardrobe hooks.
/// Must be called after `sixsex_mods::host::set_detour` and `sixsex_mods::host::set_title_tls_index`,
/// before the title's first instruction runs.
pub fn install(base: usize) {
    undress::install(base);
    swap::install(base);
    wardrobe::install(base);
}
