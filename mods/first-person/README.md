# First Person

A first-person camera, on foot and in vehicles, as **camera view 4** of the game's own camera
selector. It has its own **First Person** tab in **Mod Settings** (pause menu), switched on and off
live, no restart.

| Button | What it does |
| --- | --- |
| **Hold D-pad down + X** (keyboard: hold Z or Down arrow + Space) | The game's camera change: view 1 > 2 > 3 > **4 = first person** > 1 |
| **F4** | First person on / off directly |

First person stays on while you aim and shoot, and when you get in or out of a vehicle.

It needs the **6sex-mods** menus (the main download) for its Mod Settings tab.

## Install

1. Install 6sex-mods first (main README, steps 1-3).
2. Download `first-person-*.zip` from the Releases page and extract it **into the `6sex-framework` folder**, so
   you get `6sex-framework\mods\first-person\` (with `Cargo.toml` and `src\` in it).
3. In the same `Cargo.toml` where you added 6sex-mods, add one more line (fix the `../` count the same way):

   ```toml
   first-person = { path = "../6sex-framework/mods/first-person" }
   ```

4. In your launcher's run routine, right **before** `sixsex_mods::pause_entries::install(image_base);`, add:

   ```rust
   first_person::install(image_base);
   ```

5. Build as in the main README (step 4) and start the game. Pause menu > **Mod Settings** > **First Person**,
   switch **First person view** on, then use the camera change or F4.

## Saved choices and start switches

Your choice is kept in `mods.ini` (`first_person.enabled = 1`). At start, `SIXSEX_MOD_FIRST_PERSON=1` switches
it on (the `mods.ini` choice still wins); `SIXSEX_MOD_FIRST_PERSON=0` leaves the mod out entirely.

Optional tuning: `SIXSEX_FP_KEY` (default `F4`), `SIXSEX_FP_FORWARD` / `SIXSEX_FP_UP` (eye position on foot, metres,
default 0.11 / 0.06), `SIXSEX_FP_CAR_FORWARD` / `SIXSEX_FP_CAR_UP` (in vehicles), `SIXSEX_FP_NEAR` (near clip, 0.06),
`SIXSEX_FP_FOV` / `SIXSEX_FP_CAR_FOV` (field of view, 0 = the game's), `SIXSEX_FP_START=1` (start in first person).

To remove it: delete the two lines from steps 3 and 4 and build again.
