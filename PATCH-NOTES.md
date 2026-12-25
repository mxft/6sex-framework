## 6sex-mods v0.7.89

### VISF scene audio

- Scene impacts now play in sync with controller feedback. You can also hear them with vibration off or when using a keyboard.
- Adjust **Impact Volume** under **Pause → Mod Settings → Intimacy**. Choose Off, Low, Medium (default) or High. This setting leaves voices and controller vibration unchanged.
- Scene loops rotate through four Standard sounds without repeating a clip twice in a row. Even at High volume, the louder High clips stay exclusive to the dance gesture.
- All three volume levels use half the gain of the initial test build.

### 6sex Mod Manager v0.3.89

The redesigned manager includes a maximize button. Use the manager to install the update if you have VISE. Extracting the universal ZIP over VISE replaces its XInput proxy.

---

## 6sex-mods v0.7.88

This update focuses on VISF. The package and **6sex Mod Manager v0.3.88** no longer include Custom Radio, Spotify integration, the station editor or the Chainsaw weapon.

The loader skips copies of both plugins left by earlier installs. Your music, playlists and settings stay in place. The game’s own radio is unchanged.

### Installation and compatibility

- For VISE on LARP with native DLL loading, use the matching manager to keep VISE's XInput proxy. Manually extracting the ZIP over VISE will replace its proxy.
- Optional VISE keyboard and controller presets leave the default VISE menu and hub shortcuts free.

- **6sex Mod Manager** detects LARP installations and supports manual installation from a local ZIP.
- The package includes community ViceHook with Lua and Luau support. The manager preserves disabled plugins and custom ViceHook builds.
- The framework runs from `bin/sixsex_mods.dll`. Plugins use `sixsex_mod_init` and the `sixsex_sdk_*` API.
- Launcher backups go in `6sex-backup`. Texture backups use `.6sex-orig`. The main log is `logs/6sex-mods.log`.
