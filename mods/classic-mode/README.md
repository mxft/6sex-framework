# Classic Mode

A gameplay mod with four switches in its own **Classic Mode** tab of **Mod Settings** (pause menu),
switched on and off live, no restart:

| Switch | What it does |
| --- | --- |
| **Free combat** | Guns work everywhere: no-weapon areas, calm zones and protected targets no longer stop you. |
| **Kill essential characters** | With Free combat: the other protagonist, companions and story characters can be hurt and killed. |
| **Kill mission allies** | With Free combat: allies on your side in a mission can be targeted too. |
| **Free karma** | No negative reputation or relationship changes from what you do. |

It needs the **6sex-mods** menus (the main download) for its Mod Settings tab.

## Install

1. Install 6sex-mods first (main README, steps 1-3).
2. Download `classic-mode-*.zip` from the Releases page and extract it **into the `6sex-framework` folder**, so
   you get `6sex-framework\mods\classic-mode\` (with `Cargo.toml` and `src\` in it).
3. In the same `Cargo.toml` where you added 6sex-mods, add one more line (fix the `../` count the same way):

   ```toml
   classic-mode = { path = "../6sex-framework/mods/classic-mode" }
   ```

4. In your launcher's run routine, right **before** `sixsex_mods::pause_entries::install(image_base);`, add:

   ```rust
   classic_mode::install(image_base);
   ```

5. Build as in the main README (step 4) and start the game. Pause menu > **Mod Settings** > **Classic Mode**.

## Saved choices and start switches

Your choices are kept in `mods.ini` (`classic_mode.free_combat = 1` and so on). At start,
`SIXSEX_MOD_FREE_COMBAT=1`, `SIXSEX_MOD_KILL_ESSENTIAL=1`, `SIXSEX_MOD_KILL_ALLIES=1` and `SIXSEX_MOD_FREE_KARMA=1`
switch them on (the `mods.ini` choices still win); `SIXSEX_MOD_CLASSIC_MODE=0` leaves the mod out entirely.

To remove it: delete the two lines from steps 3 and 4 and build again.
