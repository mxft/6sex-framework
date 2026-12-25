## 6sex-mods v0.7.87

This first release for LARP includes **6sex Mod Manager v0.3.87**. Download the manager below and select your LARP folder. For a manual install, use the universal ZIP from the same release.

- A pink heart identifies the NPC approaching Jason. Focus on her to respond or keep walking to pass.
- Toggle animation packs under **Pause → Mod Settings → Animation Packs**. Hold **F9** or **LB + Y** to adjust each actor’s outfit separately.
- Private dances now support the **Spank** prompt, voice reactions and handprints. Tap for Spank or hold for a VIP offer when both are available.
- OCum uses scene depth to hide effects behind characters and objects.

### Installation and compatibility


- **6sex Mod Manager** detects LARP installations and supports manual installation from a local ZIP.
- The package includes community ViceHook with Lua and Luau support. The manager preserves disabled plugins and custom ViceHook builds.
- The framework runs from `bin/sixsex_mods.dll`. Plugins use `sixsex_mod_init` and the `sixsex_sdk_*` API.
- Launcher backups go in `6sex-backup`. Texture backups use `.6sex-orig`. The main log is `logs/6sex-mods.log`.
