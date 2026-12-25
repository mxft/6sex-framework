# 6sex-mods

This work is derived from [fxceless/bbc-mods](https://github.com/fxceless/bbc-mods).

In-game pause-menu **Mod Settings**, gameplay mods, a universal DLL mod loader, and **6sex Mod Manager** for **[LarpCity (LARP)](https://git.larpcity.xyz/larpcity/larp)**.

# Attach your log files when reporting a bug

Please include your logs, launcher name and version, 6sex-mods version, and the exact steps that caused the problem.

1. **Save your logs before restarting.** Reproduce the problem, close the game, and copy the files before launching again. 6sex-mods overwrites `6sex-mods.log` on startup.
2. **Find the `logs` folder.** It’s next to the `bin` folder.
3. **Include `6sex-mods.log`** and the affected mod’s log, such as `vi-body.log` or `salon-plus.log`. If `6sex-mods.log` is missing, use `6sex-loader.log` or a launcher crash log. For crashes, also include `data\7952987A\crashes.log` if available.
4. **Attach the files to the issue description.** Remove private information first. Drag in the `.log` or `.txt` files, or a `.zip` containing them. Wait for GitHub’s upload link to appear before submitting.

## Community ViceHook

This fork ships [ViceHook 0.33.0](https://github.com/0x000NULL/vicehook/releases/tag/v0.33.0) with its Lua and Luau hosts. Keep your preferred trainer, including Kerosene. The bundle leaves trainer selection to you. See [Installing ViceHook mods](#installing-vicehook-mods) for plugin and script locations.

## First installation

Start with a clean LARP mod folder. Close the game, open **6sex Mod Manager**, select the LARP folder, and choose **Install → Manual install (.zip)** for a local build. Select `6sex-mods-universal-*.zip` from the same build.

The manager saves settings in `6sex-mod-manager` under your local app data folder. It uses `6sex-backup` for launcher backups and `.6sex-orig` for original texture archives. Keep any earlier backups separately.

Framework plugins must export `sixsex_mod_init` and use the `sixsex_sdk_*` API in `bin/sixsex_mods.dll`.

## In-scene controls

The tables use **Default (Full KB)** for keyboard and **Standard** for controller. In **Pause → Mod Settings → Intimacy → Show Keybinds**, select **Keyboard & Mouse** or **Controller** to see and change your bindings. The **Swapped** controller preset exchanges **LB** and **RB** for scene actions and movement.

Saved entries in `intimacy-keys.ini` override the preset. For example, `next_pack = None` disables the keyboard shortcut for switching to the next pack. To restore it, select a binding under **KB+M: Next Pack** or set `next_pack = Backslash, Insert`.

On DualSense, **LB / RB** correspond to **L1 / R1**, **LT / RT** to **L2 / R2**, and **A / B / X / Y** to **Cross / Circle / Square / Triangle**. **L3** and **R3** mean clicking the left and right sticks.

| Action | Xbox | Keyboard |
| --- | --- | --- |
| Open the choice dialog near a partner | Unassigned | F7 |
| Quick Start near a partner or nearby NPC | LB + D-pad up | F8 |
| End the scene | LB + B | Backspace or F10 |
| Previous position | LB + D-pad left | `[` or Page Down |
| Next position | LB + D-pad right | `]` or Page Up |
| Previous animation pack | LB + A | Delete |
| Next animation pack | LB + X | Backslash or Insert |
| Slow down | LB + D-pad down | `-` or Numpad − |
| Speed up | LB + D-pad up | `=` or Numpad + |
| Cycle camera | LB + RB | F6 |
| Cycle outfit / open individual controls | Tap / hold LB + Y | Tap / hold F9 |
| Climax | LB + R3 | C |
| Lower / raise erection angle | Unassigned | Numpad 1 / 3 |

- **Shift + F8** starts with the alternate outfit preset. Which clothes stay on depends on the actors.
- **LB + D-pad up** starts a scene in free roam and increases speed during a scene. Speed changes in steps of 0.2× between 0.4× and 2.5×.
- At the end of a pack, **Next position** continues into the next compatible enabled pack. If only one pack is available, it wraps to the first position.

**Custom Radio** shares **F6**, `[`, `]`, **Page Up / Down** and some **RB** combinations with scene controls. On the TKL preset, **Home / End** also adjust radio volume. If both features respond, rebind the affected scene controls under **Intimacy**.

### Climax

With **Ejaculate & Climax Effects** enabled, the characters play a short reaction where available. Pressing the shortcut again during playback won’t restart it. By default the scene returns to the current position. Turn on **End Scene After Climax** to finish instead.

Matching reactions cover 126 stages, including the seven POV positions. Vehicle scenes use effects only. Body effects follow the moving mesh and are skipped if the surface is unavailable. Adjust intensity and automatic timing under **Intimacy**.

The update includes the animations, textures and both DLLs. Animation sources include Billyy’s OStim clips. Effect resources are adapted from OCum Ascended.

### Individual outfit controls

Tap **Cycle Outfit** to cycle presets. Hold it for **0.4 seconds** to change one actor’s clothes during a scene. The defaults are **LB + Y** on Xbox and **F9** on keyboard. With the default controller binding, **LT + Y** also works if no other action uses it.

| Action | Xbox | Keyboard |
| --- | --- | --- |
| Switch between player and partner | D-pad left/right | Left/right arrows |
| Select a clothing group | D-pad up/down or right stick | Up/down arrows |
| Toggle the selected group | A | Enter |
| Close the menu | B | Backspace |

You can toggle tops, bras or pasties, bottoms, underwear, shoes, and accessories separately. Groups the actor doesn’t have show **Unavailable**. Your choices carry over when you switch positions. After editing, close the menu and tap **Cycle Outfit** to restore both original outfits.

## Body Studio

**Body Studio v1.5.5** respects earring changes made in **Accessories** and keeps the original OBody outfit saved until restoration is confirmed. Keep your existing presets and grooming files.

## Vocal intensity

**Vocal Intensity** is available under **Pause → Mod Settings → Intimacy**. Choose **Soft** to keep the original voices, **Normal** for occasional extra reactions, or **Wild** to hear them earlier and more often. Normal is the default.

## Camera and movement controls

Use **LB + RB** or **F6** to cycle through Game Camera, Scene Free Orbit, both actors’ POVs and Cinematic Close-Up. Release the bumpers before moving the camera. The following controls apply to all four mod cameras.

| Action | Xbox | Keyboard and mouse |
| --- | --- | --- |
| Look left / right | Right stick left / right | Move the mouse or use J / L |
| Look up / down | Right stick up / down | Move the mouse or use I / K |
| Zoom in / out | RT / LT | Scroll up / down or use O / P |

In **Pause → Mod Settings → Animation Packs**, toggle individual packs for new scenes and position changes. If you turn off the pack currently playing, the current position continues until you switch. Your choices are saved in `mods.ini`. Newly installed packs start enabled.

### Adjust scene or actor position

Select **Whole Scene** to move both actors together, or select the player or partner to adjust just that actor. **Reset** affects only the selected target. To use the last column, select **TKL / 60% (No Numpad)** under **KB+M Preset**. With this preset, use **Insert** for the next pack, `-` / `=` for speed and **Semicolon / Apostrophe** to lower or raise the erection angle.

| Action | Xbox | Full keyboard | TKL / 60% |
| --- | --- | --- | --- |
| Cycle target | RB + R3 | Numpad 0 | Backslash |
| Move left / right | RB + left stick left / right | Numpad 4 / 6 | Left / right arrow |
| Move forward / back | RB + left stick up / down | Numpad 8 / 2 | Up / down arrow |
| Raise / lower | RB + right stick or D-pad up / down | Numpad 9 / 7 | Home / End |
| Rotate left / right | RB + right stick or D-pad left / right | Numpad Divide / Multiply | Comma / period |
| Reset | RB + L3 | Numpad 5 | Slash |

Hold **Shift** while nudging or resetting on the keyboard to target the whole scene temporarily, provided Shift is free as a scene modifier. For continuous movement, assign **KB+M: Move Scene (Hold)** under **Intimacy**. Hold that key and use **WASD** to move the whole scene, **E / Q** to raise or lower it and horizontal mouse movement to rotate it. **Space** and **C** also raise and lower the scene while the modifier is held.

During Lucia’s pole and VIP lap dances, you can also hold **RB** and use the sticks to adjust placement. Reset with **RB + L3**.

**Free Scene Movement** is off by default. Enable it under **Intimacy** to move the whole scene through walls, furniture and floors.

[See the patch notes](PATCH-NOTES.md)

## Interface language

In **Mod Settings → Language**, choose **简体中文** for Simplified Chinese or **English** to use English throughout. **Default** keeps the interface in English and lets Custom Radio follow the game language. The choice is stored in `6sex-language.txt` beside `mods.ini`. In 6sex Mod Manager, use **简体中文 / English** in the title bar to set the manager language separately. Text with no translation stays in English.

## VISF club shifts

Lucia can clock in at Delights Cabaret and NINE1NINE as well as Jack of Hearts. At Delights, approach the cage to start a show or switch moves. At NINE1NINE, choose **Dance on Stage** and then **Return to Floor** to continue the same shift. Use **Clock Out** to finish work. VIP placement at NINE1NINE is experimental.

### Jason’s private dances

Release both bumpers, then use **X** on Xbox or **Square** on DualSense. On keyboard, use **B** or **G**.

- **Tap** when **Spank** appears. The prompt depends on the dancer’s position and whether she’s within reach.
- **Hold for 0.65 seconds** when **Happy Ending** appears to accept the offer. If both actions share one prompt at Jack of Hearts, release before the hold completes to choose **Spank**.

| Club | When the offer appears | Price |
| --- | --- | --- |
| Jack of Hearts | The upstairs dance’s cash stack drops to $250 or less | Free |
| Delights Cabaret | During the timed Continue/Exit choice | $150, free after four tips |
| NINE1NINE | During the timed Continue/Exit choice | $500, free after four tips |

Finish the hold before the countdown ends. Choosing Continue or Exit cancels the offer. **VIP Spanking** and **Strip Club VIP Happy Ending (Jason)** have separate switches under **Intimacy**.

The mod reads the game’s controls to recognize the timed choice. It checks small areas of the foreground HUD locally for the cash stack at Jack of Hearts or as a fallback for English and Russian prompts. It does not save or send those images. Disable **Strip Club VIP Happy Ending (Jason)** to turn off offers and HUD sampling.

## Partner prompts

For **Spend Time** and **Send Home**, use the on-screen prompts (normally **Y** and **X** on Xbox). In the keybind settings, **Game Prompt (Default)** uses the game’s current mapping.

Turn off **Jason & Lucia Prompts** in **Pause → Mod Settings → Intimacy** to hide **Spend Time** and partner prompts at furniture, by walls, and inside or near parked cars. The switch defaults to on. You can still send an invited partner home, use manual shortcuts and interact with other contacts.

## Included Mods

| Module | What it does |
| --- | --- |
| **Mod Settings** (`src/pause_entries.rs`, `src/native_screen.rs`, `src/switches.rs`) | Adds a native **Mod Settings** entry to the pause menu (ESC), directly below **Settings**. Every installed mod gets its own tab with toggles and choices, controller and keyboard support, instant live changes (no restart), and persistence in `mods.ini`. |
| **Custom Radio & Free Spotify** (`mods/custom-radio`) | Adds native **Spotify**, **YouTube**, and **Local Music / Web Stream** stations straight into the game's Radio Wheel, a **native Radio app on Jason's smartphone** (full-screen player with album art, progress bar & native `A` / `D-Pad` / `R3` / `B` prompts, chaining cleanly with VISF's Pester & Fappages), **and physical world radio sets** (house/gym radios within 25 m with squared distance fade & native `Y` volume). Features dedicated custom icon tiles (no vanishing stock icons, safe with *The Vault*), native station names, headphones mode on foot (`RB + D-Pad Down` or phone Play/Pause), native help text notifications (track & volume, configurable for on foot and in vehicles), 12 in-game languages matching the game's language setting, live framed Spotify album art, car radio on/off switch detection, controller `RB` chords (`RB + D-Pad Right/Left/Down/R3`), car-radio loudness calibration, and dynamic ducking during phone calls, dialogue, and cutscenes. Works with **Free Spotify** (`open.spotify.com` or Desktop app), YouTube playlists/videos, and local MP3/WAV/FLAC/M4A/OGG folders. Includes the noob-friendly **`Edit-Radio-Stations.cmd`** GUI Station Editor (also launchable with 1 click inside 6sex Mod Manager). |
| **Undress, Character Swap & Wardrobe** (`mods/undress-wardrobe`) | Adds a dedicated **CLOTHES** tab to the loadout wheel (`WEAPONS \| ITEMS \| CLOTHES`, cycled with `RB` / `Q`, toggle live with `A`/`Cross`/`Enter` or `D-pad Down`; works in both Hold and Hold & Release loadout modes); lets Lucia play as **Lucia**, **Mandy**, or **Vicki** via **Mod Settings → Undress** while keeping each character's own body shape, skin, nipples/areolas, and exact skin-tone-matched genitals intact; and adds a **Mandy and Vicki** mix-and-match tab (33 outfits & individual pieces) to Lucia/Mandy/Vicki's safehouse wardrobe. |
| **Car Trunk Wardrobe** (`mods/car-wardrobe`) | Stand behind your **Personal Vehicle** or **last-driven vehicle** for a native 3D floating **`Wardrobe`** button prompt (`INPUT_CONTEXT_X` — Keyboard/Mouse, Xbox & DualSense) that **instantly** opens the game's real **Safehouse Wardrobe** right at the back of your car (using background native asset & catalog pre-warming). Works for **Jason**, **Lucia**, **Mandy**, and **Vicki** with full savegame persistence, **VI CBBE Body Studio & Naked Wardrobe**, and the **Mandy and Vicki** tab. Toggleable anytime under **Pause Menu → Mod Settings → Car Trunk Wardrobe**. |
| **Lucia Emotes** (`mods/lucia-emotes`) | Adds a **100% native 4th `EMOTES` tab** directly inside the loadout radial wheel (**`WEAPONS \| ITEMS \| EMOTES \| CLOTHES`**, cycled with `RB` / `Q`) for **Lucia** and female character swaps (**Mandy**, **Vicki**, etc. — automatically hides on **Jason**). Features **8 custom 128×128 MSAA radial icons**, **71 native `anim.rpf` clips** (**Twerk**, **Seductive Dance**, **Strip & Tease**, **Floor & Lounge**, **Flirt & Model**), **12 included solo `.panim` poses** (plus drop-in `mods\lucia_emotes\poses\` support with optional breast/butt spring physics), **5 native `FaceEngine` moods**, native bottom-right [emote controls](#lucia-emotes-controls), and live toggles under **Pause Menu → Mod Settings → Lucia Emotes**. |
| **Classic Mode** (`mods/classic-mode`) | Play it the old-school way. Independent switches in **Mod Settings** & **6sex Mod Manager**: **Free combat** (guns work everywhere — no-weapon areas, calm zones, and protected targets no longer stop you), **Steal any car** (steal any vehicle including neighborhood and locked cars using vanilla the Xbox title break-in/minigame mechanics with full police alerts), **Kill essential characters**, **Kill mission allies**, **Free karma** (no negative reputation or relationship changes), and **Reset karma & relationship to positive max** (maxes Jason & Lucia's relationship to 100/100 and resets reputation/temperament stats to positive max immediately and on save load). |
| **First Person** (`mods/first-person`) | First-person camera on foot and in vehicles as camera view 4 of the game's own camera selector (hold D-pad down + X, or keyboard Z / Down arrow + Space), or press **F4** directly. Stays on while aiming, shooting, and entering/exiting vehicles. |
| **Chainsaw Weapon (WIP)** (`mods/chainsaw`) | **Work In Progress (WIP)** native playable gas Chainsaw (`prop_am_chainsaw_01a`) added directly to the game's Weapon Wheel (**Melee wedge**, coexisting alongside your Hunting Knife with a custom 256×256 icon and `"Chainsaw"` label). Includes embedded Vice City 2-stroke pull-start, idle, and rev audio, two-handed procedural arm IK, pull-start crank, stationary combo swing, forward thrust (**Hold `R2` / `RT` / `LMB`**), wide horizontal crowd sweep (**Hold `L2 + R2` / `LT + RT` / `RMB + LMB`**), crouch support, full **PlayStation DualSense** support (analog `R2`/`L2`, adaptive triggers, and 48 kHz USB HD haptic feedback), and native in-game gore/dismemberment, blood spray, vehicle sparks, and controller rumble. *(WIP note: minor pinching on one arm is still being refined for a future update.)* |
| **VI CBBE — Body Studio v1.5.5** (`mods/vi-body`) | Customize Lucia, Mandy, Vicki and Jason in nine categories. Character Swap mixes compatible faces, hair and bodies. Includes face and body presets, OBody, live previews, starter presets and the preset installer. |
| **VISF — VI Sex Framework (WIP)** (`mods/intimacy`) | **Work In Progress (WIP)** native pair and trio animation framework supporting **BOTH playable protagonists (Jason & Lucia — including Jason ↔ Lucia mutual intimacy & Character-Swapped Mandy & Vicki)**. Includes the **SFM First-Person POV Pack** (`sfm_pov_pack`, 7 positions) with automatic POV and upper-body hiding, plus [shortcuts for switching positions and packs](#in-scene-controls) across the POV pack and 24 third-person packs (**196 positions across 25 bundled `.panim` packs**). Also includes **Lucia Reversed Escort / Stripper Incall App (Fappages)** (manage Lucia's own live incall listing at Standard `$250–$450` or VIP `$400–$750`, accept 9 paying male clients via reversed WhatUp! chat, perform **Private Apartment Pole Shows** OR **Private Floor/Twerk & Strip Shows** in any safehouse without a pole for live **3D `anm_paper` flying cash tips** + full payout, give **Private Apartment Couch/Chair Lap Dances** with `+$250` VIP Happy Ending upsells, and earn real Wallet cash on Full VIP VISF sessions; legacy *Hire Male Escorts* mode stays toggleable in Mod Settings) + **PlayStation DualSense Support, Thrust-Impact Haptics & 4-Level Controller Rumble**. Also includes **Native Jack of Hearts Strip Club Job** (clock-in, solid stage unlock, real brass pole snapping, off-stage tipping patrons, and 2F VIP booth private dances + VISF happy endings), **Jason ↔ Lucia Mutual Intimacy**, **Club & Street Flirting ("Rizz") for Jason (women) & Lucia (men)**, **Pester v2 (50 Unique Women, 0% Rejections + 50 AI Portraits)**, **Lucia Street Escort & Street Twerk** (works on **any outdoor street** — press **`T`** on KB or **`LB + D-Pad Down`** on controller on foot as Lucia/Mandy/Vicki), **Playable Lucia Support** (6 story male contacts, **Siren** for booking female dancers and inviting women on dates, **Fappages & Pester Men's Editions**, skin-tone-matched male NPC genitals with 6-bone erection posing, male-to-female cunnilingus/facesitting/69 tracking, 42-slot full strip, and automatic Character-Swapped Mandy/Vicki anatomy), **Customizable KB+M & Controller Keybinds**, **Real Crib Furniture** across **15 safehouses**, **Public & Alley Walls**, **Parked Car Sex & Open Pickup Truck Beds**, **Jason's Fappages** (10 female escorts), **Mandy** (*Pipework* sink branch + Contacts & WhatUp! Bootycall), and **196 positions across 25 bundled `.panim` packs**. **⚠️ Compatibility Warning:** Having other mods enabled alongside VISF may potentially cause bugs or conflicts — disable other mods while using VISF if you hit any issues. **1-Click Texture Patchers:** Click **Apply Pester & Fappages UI Patch** inside 6sex Mod Manager (or run `Pester-UI-Patcher.exe`) for Pester's 50 AI portraits + custom phone icons, and **Apply Mandy Areola Patch** (or `Mandy-Areola-Patcher.exe`) for Mandy's matching chest areolas. |

This repository contains no game files, assets, or executable code from the game. Every module verifies the target function bytes before patching anything and cleanly skips if bytes do not match.

---

## Flirting

On foot in free roam, hold **LT** or your aim key (right mouse button by default) to focus on an eligible NPC. Press **Y** or the key shown beside **Flirt** as soon as the prompt appears. You can act while the camera is still turning. If you switch targets, press again.

## Ambient NPC Propositions

Men can approach Lucia on foot in clubs or on the street. Choose **Negotiate with Client** to set a rate and lead him to a nearby spot, or **Wave Client Off** to decline. No car or twerking is required.

In clubs, a woman can approach Jason first. A pink heart above her head identifies her in a crowd. It hides while you focus on her and fades if you walk away. Keep her in focus and choose **Play It Smooth** (Xbox **Y**) or **Be Bold** (Xbox **X**) using the prompts in the bottom-right corner. Walk away or ignore her for 15 seconds to pass. Both openers get a 15 percentage point boost. Follow-up replies use the usual interest system.

Automatic offers are off by default. Enable **Pause Menu → Mod Settings → Intimacy → Ambient NPC Propositions** to try them in free roam. The mod skips mission entities and script-owned pedestrians. If it cannot verify the game layout or mission state, automatic offers stay inactive. Manual flirting and roadside drivers still work with the setting off.

## Strangers on Jason’s phone

Strangers is included in the normal mod DLL for stock LARP. It needs no separate setup or texture patch. In **Mod Settings → Intimacy**, turn on **Intimacy Framework** and **Strangers (Jason's Phone)**. Strangers is off by default. Leave **Club & Street Flirting (Jason & Lucia)** on to meet new contacts (Strangers only saves Jason's flirts for now).

After a successful flirt, open Strangers on Jason's phone. Like a card to message the contact through WhatUp! and invite her back in her saved outfit. To remove a card, press **Y** or **Delete** twice on the same card, at least a quarter second apart and within four seconds. Restart to reuse a deleted slot.

Up to 31 contacts and their portraits stay in the local `strangers` folder beside the runner. A portrait uses one frame from the focused game window only. If Windows blocks capture or the game loses focus, the contact stays saved without a new photo.

## Launcher support

**LarpCity (LARP) is the only supported launcher.** You can still select an existing VODKA folder with **Browse** and install or restore mods manually at your own risk. Automatic mod updates are disabled for that folder. Switching back to LARP restores your update preference.

All 6sex-mods and VISF are loaded via a **universal, version-independent DLL loader** (`xinput1_4.dll` + `sixsex_mods.dll`):

- **LarpCity (LARP)** (`v1.2.2+` through `v1.4+`, both **NVIDIA** and **AMD** builds): Installs into `bin\xinput1_4.dll`, `bin\sixsex_mods.dll`, `bin\mods\custom_radio.dll`, `bin\mods\chainsaw.dll`, `bin\mods\vi_body.dll`, `bin\mods\car_wardrobe.dll`, `bin\mods\lucia_emotes.dll`, `mods\lucia_emotes\poses\*`, and `mods\intimacy\packs\*` without ever replacing `bin\larp.exe` — stays intact across upstream **[larpcity/larp](https://github.com/larpcity/larp/releases)** updates.
- **Supports extra drop-in DLL plugins** in `mods\*.dll` exporting `extern "C" fn sixsex_mod_init(base: usize, tls_index: u32)`.

---

## The Easy Way: 6sex Mod Manager (No Building Needed)

1. Open **[Releases](../../releases)** and download **`6sex-Mod-Manager.exe`** from the latest release.
2. Run it. *(If Windows SmartScreen warns because the exe is unsigned, click **More info → Run anyway**.)*
3. On the **Install** tab, choose a detected LARP folder or use **Browse** to select the folder containing `bin\larp.exe`. If you need the launcher, choose **Get LARP**.
   - On **LARP**, when a newer upstream release is out on **[larpcity/larp](https://github.com/larpcity/larp/releases)**, Step 1 shows an **Update to vX.Y.Z** button that updates LARP in place while keeping your mods, `mods.ini`, `options.ini`, `launch.ps1`, saves (`data\`), and shader cache (`cache\`) intact.
4. Step 2: Click **Install**. The manager downloads the universal mod package (`6sex-mods-universal-*.zip`), verifies its SHA-256 checksum, and installs `xinput1_4.dll`, `sixsex_mods.dll`, `custom_radio.dll`, `chainsaw.dll`, `vi_body.dll`, `car_wardrobe.dll`, `lucia_emotes.dll` (+ starter solo `.panim` poses), and VISF `.panim` animation packs in your LARP folder along with community ViceHook.
5. **Mods** tab: Toggle the mods you want and click **Play**. You can also toggle them live in-game under **Pause Menu → Mod Settings**.

- **Automatic updates**: On launch, 6sex Mod Manager checks the release repository shown under **Settings → Updates** for newer mod packs (toggleable under **Settings → Updates → Auto-update mods**) and notifies you if a newer `6sex-Mod-Manager.exe` is out (1-click self-update).
- **Undo anytime**: Click **Restore** on Step 4 to cleanly remove installed mod DLLs (`xinput1_4.dll`, `sixsex_mods.dll`, `mods\custom_radio.dll`, `mods\chainsaw.dll`, `mods\vi_body.dll`, `mods\car_wardrobe.dll`, `mods\lucia_emotes.dll`). Your `mods.ini`, `custom-radios\`, `mods\lucia_emotes\poses\`, and launcher exe stay untouched.
- **Controls**: Mouse, keyboard (`↑`/`↓`/`←`/`→`, `Enter`, `Esc`, `Q`/`E` for tabs, `P` to play), or controller (D-pad / stick, `A`/`B`, `LB`/`RB`, `Start`).
- **Requirements**: Windows 10 or 11 (WebView2 runtime, pre-installed on Windows 11). Needs no administrator rights and modifies nothing outside your launcher folder.

---

## Installing ViceHook mods

Close the game. In **Mods → ViceHook**, choose **Open launcher folder**. On a fresh install, the `mods` folder is beside `bin` on LARP.

| Files | Location |
| --- | --- |
| Community runtime | `mods\ViceHook.dll` |
| Script hosts | `mods\ViceLua.asi` and `mods\ViceLuau.asi` |
| ASI plugins, including compatible VISE plugins | `mods\` |
| Lua mods | `mods\scripts\<name>\main.lua` |
| Luau scripts | `mods\scripts\` |
| VISE packages with `vise.mod.json` | `mods\packages\<id>\` |

Only install trusted plugins. For Kerosene, copy `Kerosene.asi` and its entire `Kerosene` folder side by side into `mods\`. Keep the existing `xinput1_4.dll`. Check `mods\ViceHook.log` for the plugin load result.

**Shared installations.** The manager upgrades recognized older official DLLs and respects disabled files. An existing unrecognized build or a copy in `bin\mods` is marked **External** and keeps its own plugins. Use that copy’s folder for scripts and plugins. **Restore** leaves the shared runtime and scripts in place for other mods.

## Custom Radio & Free Spotify Setup

The radio wheel expands when you have more than 30 stations in total. Use **LT / RT** to skip tracks on the active custom station. Custom Radio remembers your last station in `custom-radios\cache\last_station.txt`. To reset it, close the game and delete that file.

### New Game crash with the original radio wheel patch

If you installed the original wheel patch and New Game stops at `0x03BDDB83`, check `logs\custom-radio.log` for `custom icons via RequestTiledTex`. That patch can keep icon requests alive when the game unloads the store (#85). The corrected build logs `streaming=on-demand` when it registers the icon store.

Close the game and restore the bundled `custom_radio.dll` from your 6sex-mods release to `bin\mods\` on LARP. Move any override at `mods\custom_radio.dll` outside the plugin folders first. Keep your `custom-radios\` folder and `mods.ini`.

### Easiest Way: Use the GUI Station Editor (`Edit-Radio-Stations.cmd`)

You do **not** need to edit any text files to create stations or change radio options:

1. In **6sex Mod Manager → Mods → Custom Radio & Free Spotify**, click **Edit Radio Stations** — **or** open your LARP folder and double-click **`custom-radios\Edit-Radio-Stations.cmd`**.
2. Use the buttons in the window to manage your stations:
   - **+ Add YouTube Playlist**: Paste any YouTube playlist or video link (the station name auto-fills from YouTube). If `yt-dlp` / `ffmpeg` aren't installed yet, click **Install YouTube Tools** at the bottom once.
   - **+ Add Local Music Folder**: Pick any existing folder of `MP3 / WAV / FLAC / M4A / AAC / OGG / WMA` songs on your PC, or create a new folder inside `custom-radios\`.
   - **+ Add Internet Radio**: Paste any direct Icecast / Shoutcast `.mp3` or `.aac` stream URL.
   - **Free Spotify (Web Player or Desktop)**: Included out of the box — open [open.spotify.com](https://open.spotify.com) in Chrome/Edge/Brave/Firefox (or the free Spotify Desktop app), press Play on a song once so Windows sees Spotify, and select the green **Spotify** icon on the in-game Radio Wheel.
   - **Settings tab**: Adjust default volume, Shuffle, Radio Clock, Pause in Menu, Cutscene/Phone Ducking, Headphones (Play on Foot), and the track / volume notifications on foot and in vehicles.
3. Click **Save All Changes**. If the game is already running, apply changes live via **Pause Menu → Mod Settings → Custom Radio → Reload Stations**.

Custom Radio remembers the last volume you chose in game across restarts. Changing the default volume in the editor or `stations.ini` overrides that choice on the next reload or launch. To reset the saved volume, close the game and delete `custom-radios\radio-volume.txt`.

### Manual Way (Without Using the `.CMD`)

Everything the `.CMD` editor does is stored in plain text in **`<launcher folder>\custom-radios\stations.ini`**, which you can open and edit in Notepad at any time:

```ini
[settings]
volume = 70
play_on_foot = 0
duck_in_cutscenes = 1
pause_in_menu = 1
notify_track_foot = 1
notify_track_vehicle = 1
notify_volume_foot = 1
notify_volume_vehicle = 1
shuffle = 1
radio_clock = 1
ytdlp_path =
ffmpeg_path =

[station.spotify]
name = Spotify
type = spotify

[station.my_youtube]
name = Late Night Drive
type = youtube
url = https://www.youtube.com/playlist?list=YOUR_PLAYLIST_ID
shuffle = 1

[station.my_folder]
name = My MP3s
type = folder
path = C:\Users\YourName\Music\ViceCity
shuffle = 1

[station.lofi]
name = Vice Lo-Fi FM
type = stream
url = https://streams.ilovemusic.de/iloveradio17.mp3
icon = https://example.com/lofi-logo.png
```

- **Custom station icons**: Add `icon = <image URL or file path>` to any station to replace its Radio Wheel and phone icon. Supported formats are PNG, JPG, WEBP, GIF, BMP and ICO. Images are decoded by the mod itself, so this works on Windows and under Proton/Wine.
  - **URL**: e.g. `https://example.com/logo.png`. Downloaded icons are cached in `custom-radios\cache\icons\` and still show when you're offline.
  - **Relative path**: resolved inside `custom-radios\`, e.g. `icons\my-station.png`.
  - **Absolute path**: either a Windows path such as `C:\Pictures\logo.png` or, under Proton, a Linux path such as `/home/me/Pictures/logo.png` or `~/Pictures/logo.png`.
  - **Music folders**: an `icon.png` / `icon.jpg` placed inside the folder is picked up automatically.
  - Non-square images are fitted without cropping. Changes apply with **Reload Stations**.

- **Auto-detected local folders**: You can also simply create any subfolder inside `<launcher folder>\custom-radios\` (for example `custom-radios\My Custom Station\`) and drop `.mp3`, `.wav`, `.flac`, `.m4a`, `.aac`, or `.ogg` files into it — every folder with audio files automatically becomes its own Radio Station even without adding it to `stations.ini`.
- **Audio decoding (Windows & Proton/Wine)**: Local MP3 / FLAC / WAV / M4A / AAC / ALAC / OGG Vorbis files and MP3 / AAC / OGG web streams are decoded by a built-in decoder, with no Windows codecs or `ffmpeg` needed. This works the same under Proton/Wine, where Windows Media Foundation decoding usually fails. Opus and WMA files, plus YouTube stations, still need `ffmpeg.exe` (put it in `custom-radios\tools\` or set `ffmpeg_path`).
- **Resume Local Stations** in Mod Settings → Custom Radio is off by default. Enable it to resume each folder on the next tune, even after restarting. It takes precedence over Radio Clock for folders. A background writer saves on track start, playback pause, menu entry and station changes, with a backup every 30 seconds of playback. An abrupt exit can lose progress since the last completed write. Delete `custom-radios/radio-resume-*.txt` with the game closed to reset bookmarks.

### In-Game Radio Controls

**Audio Output** in Mod Settings → Custom Radio routes local tracks and streams to the system default or a specific Windows playback device. The choice is saved in `custom-radios/radio-output.txt`. If a selected device disconnects, reconnect it or choose another output. Spotify and game audio keep their own routing.

- **Smartphone Radio App** (open **Radio** on Jason's phone):
  - **A** — Play / Pause (on foot: puts Headphones on / off)
  - **D-Pad Left / Right** — Previous / Next Track
  - **D-Pad Up / Down** — Previous / Next Custom Station
  - **R3** (Click Right Stick) — Cycle Volume (`20% / 40% / 70% / 100%`)
  - **B** — Back to Phone Home Screen
- **Radio wheel** (open the wheel or hold **D-pad left** with a custom station selected):
  - **LT / RT** — Previous / Next Track
  - **R3** or **D-pad up** — Cycle volume in a vehicle or in Headphones mode
  - **X** or **D-pad down** — Play / pause
- **With the wheel closed**
  - **RB + D-pad right / left** — Next / previous track on a custom station
  - **RB + D-pad down** — Play / pause in a vehicle, or toggle headphones on foot
  - **RB + R3** — Cycle volume in a vehicle or in Headphones mode. Use **Y** for a nearby radio set.
- **Keyboard** (while the game has focus and is unpaused)
  - **Page Up / Page Down** or **Media Next / Previous** — Next / previous track
  - **Home / End** — Raise / lower volume by 10 percentage points
  - **F6** or **Media Play/Pause** — Play / pause
  - `[` / `]` — Previous / next custom station
- **Pause Menu → Mod Settings → Custom Radio**: Switch stations, adjust volume, toggle Headphones (Play on Foot), or click **Reload Stations** without restarting the game.
- **Local Playback Mode** lets you choose Sequential, Shuffle or Repeat one for folder stations. The current song keeps playing when you switch modes. Use existing settings follows the original shuffle options. The override is saved in `custom-radios/radio-playback.txt`.
- **Spotify Album Art**: while the **Spotify** station is tuned, its Radio Wheel slot displays the playing track's album cover in a rounded frame with a miniature green Spotify badge in the corner; when any other station is tuned (or no cover is available), it shows the full green Spotify logo.

---

## Undress, Character Swap & Mandy/Vicki Wardrobe

### Loadout Wheel — `CLOTHES` Tab
1. Open the loadout wheel with **LB** (keyboard: **Tab**) — works in both **Hold** and **Hold & Release** (`Settings → Gameplay → Accessibility → Loadout`) modes.
2. Press **RB** or **Q** to cycle from **WEAPONS** through **ITEMS** to **CLOTHES**. When available, **EMOTES** appears between **ITEMS** and **CLOTHES**.
3. Highlight **Top**, **Bra / Pasties**, **Bottoms**, **Underwear**, **Shoes**, or **Accessories** and press **A / Cross / Enter** (or **D-pad Down / Down Arrow**) to take that piece off or put it back on live while the wheel stays open — or highlight a slot and close the wheel to toggle it. Press **B** on Xbox to cancel the highlighted change.
4. Works on **Lucia**, **Jason**, **Mandy**, and **Vicki**, keeping each character's own body shape, skin tone, and nipples/areolas intact.

### Lucia Emotes controls

On **EMOTES**, highlight a move and use **LT / RT** or the **left / right arrows** to browse variants. Release **LB / Tab** or press **D-pad down / Down arrow** to perform it.

While the emote plays, use the on-screen prompts for the next move (**Y**), facial mood (**X**) or stop (**B**). The keyboard prompts follow the game’s bindings. With **Move to Cancel Emote** enabled, moving the left stick or pressing **WASD** also stops the emote.

### Character Swap (`Lucia plays as`)
- Open **Pause Menu (ESC) → Mod Settings → Undress → Lucia plays as** and select **Lucia (herself)**, **Mandy**, or **Vicki**.
- Your choice is saved to `<launcher folder>\character-swap.ini` beside `mods.ini`.

### Safehouse Wardrobe — `Mandy and Vicki` Tab
- Open the safehouse wardrobe as **Lucia**, **Mandy**, or **Vicki** and tab to **Mandy and Vicki** (`RB` / `LB`).
- Browse **33 curated outfits & individual mix-and-match pieces** (Mandy's bikinis, Vicki's bikinis, fishnets, stockings, corset, X-pasties, and full outfits) with live 3D preview on hover and **Select (`A`)** to equip.
- **Mandy and Vicki Outfit Unequip Options** work across the 33 outfit and piece entries. Select a fully worn outfit again to take it off. In a mixed outfit, select a worn piece again to take off just that piece. Hovering previews the item. Other clothing and saved combinations stay in place.
- Mix and match freely with every native wardrobe tab (**Tops**, **Bottoms**, **Footwear**, **Accessories**) — your equipped pieces persist when switching tabs and exiting/re-opening the wardrobe.
- Can be toggled on or off anytime via **6sex Mod Manager** or **Pause Menu → Mod Settings → Undress → Mandy & Vicki Wardrobe Tab**.

### Mandy Skin & Areola Texture Patch (Required for BOTH VI CBBE & VISF)
- stock game ships Mandy's chest diffuse texture (`#988` in `data\ttdb\peds\ttdb_peds_1_3.ttpf`) without painted areolas. (Lucia and Vicki's nipples, areolas, and skin-tone-matched vaginas work automatically with zero texture patches.)
- **Required once for BOTH VI CBBE (standalone or via 6sex Mod Manager) and VISF:** Open **6sex Mod Manager → Mods → VI CBBE**, **VISF**, or **Undress, Character Swap & Wardrobe** → **Mandy Skin & Areola Texture Patch** and click **Apply Mandy Areola Patch** (automatically backs up `ttdb_peds_1_3.ttpf.6sex-orig`, patches only Mandy's chest diffuse procedurally in ~1s with zero game assets redistributed, and offers 1-click **Restore Original Texture**). Apply it once and all mods share it automatically.
- **Standalone**: Download **`Mandy-Areola-Patcher.exe`** from **[Releases](../../releases)** and double-click it (or run `--status` / `--patch` / `--restore <the Xbox title folder>`).

### VISF — Lucia Street Twerk & Street Escort Controls (Any Outdoor Street)

Enable **Pole Dance & Street Twerk (Lucia)** and **Street Escort Solicitation** under **Pause → Mod Settings → Intimacy**. As Lucia, Mandy or Vicki, stand on foot outdoors near a road without a companion. Press **T** with Shift, Ctrl and Alt released, or **LB + D-pad down**, to start or stop dancing. The **EMOTES** wheel plays solo moves without attracting clients.

**OBody** uses the same controller shortcut by default. Change **Pause → Mod Settings → OBody: NPC Switcher → Controller Combo** if you use both.

Passing drivers can stop while you’re fully clothed. Stripping makes them more likely to notice you sooner. Changing outfits keeps the time you’ve already spent dancing. If no driver qualifies, a client can appear in a nearby parked car after a longer wait.

The prompts change as the encounter progresses. On keyboard, use the key shown beside each action.

| When | Xbox Y | Xbox X | Xbox B |
| --- | --- | --- | --- |
| Twerking | Next style | Remove top, strip fully, then restore outfit | Stop twerking |
| Near a waiting client | Negotiate ($200 keep outfit or $350 nude) | Wave client off | — |
| At the client’s car | Get in the passenger seat | — | — |
| Riding with the client | — | Ask the driver to park here | — |
| Parked inside the car | Exit vehicle | Front seat | Backseat or truck bed, if available |
| On foot at a secluded spot | Use the indicated spot | — | Cancel and send the client away |

### VISF — Pester & Fappages UI Art Patch & Honest Limitations
- **Pester & Fappages UI Art Patch (1-click, required once for custom photos/icons):** stock game `data\ttdb\ui\ttdb_ui.ttpf` does not ship Pester's 50 custom AI profile portraits or the custom circular Pester (flame) and Fappages (`"FP"`) phone icons. Open **6sex Mod Manager → Mods → VISF → Apply Pester & Fappages UI Patch** — or run standalone **`Pester-UI-Patcher.exe`** from **[Releases](../../releases)** (takes ~0.5s, backs up `ttdb_ui.ttpf.6sex-orig`, patches only 52 unused slots with zero copyrighted Rockstar files redistributed, upgrades cleanly from stock or v1 22-slot installs, 1-click Restore anytime). Without it, both apps still run without crashing but display stock placeholder icons/card-backs.
- **Honest VISF Limitations (WIP):**
  - Pester and Fappages are available to Jason and Lucia in free roam. The contact lists change with the protagonist. Phone meetups are unavailable during missions.
  - Siren is exclusive to Lucia in free roam. Its pink bee icon works without the UI patch. Apply the existing patch to see custom portraits in Dates.
  - Pester match history and swipe deck position reset on game restart / save reload by design (zero savegame mutation).
  - Pester women spawn their real in-game 3D gym/beach ped models & outfits with skin-tone-matched nipples, areolas, and genitals, while in-scene audio uses VISF's shared native VOFX voice pool and WhatUp! meetups use text-only replies.
  - Both guests must be nearby and on foot for a trio. Jason can start one with two women. Lucia can start one with two men or two women.

---

## Building from Source

Requires Rust stable (MSVC toolchain) on Windows:

```powershell
# 1. Universal xinput1_4.dll proxy & mod loader -> loader/target/release/xinput1_4.dll
cargo build --release --manifest-path loader/Cargo.toml

# 2. Standalone mod payload DLL -> payload/target/release/sixsex_mods.dll
cargo build --release --manifest-path payload/Cargo.toml

# 3. Custom Radio & Free Spotify plugin -> mods/custom-radio/target/release/custom_radio.dll
cargo build --release --manifest-path mods/custom-radio/Cargo.toml

# 4. Chainsaw Weapon (WIP) plugin -> mods/chainsaw/target/release/chainsaw.dll
cargo build --release --manifest-path mods/chainsaw/Cargo.toml

# 5. Car Trunk Wardrobe plugin -> mods/car-wardrobe/target/release/car_wardrobe.dll
cargo build --release --manifest-path mods/car-wardrobe/Cargo.toml

# 5. Standalone Mandy Skin/Areola Texture Patcher -> tools/mandy-areola-patcher/target/release/Mandy-Areola-Patcher.exe
cargo build --release --manifest-path tools/mandy-areola-patcher/Cargo.toml

# 6. Standalone Pester & Fappages UI Art Patcher -> tools/pester-ui-patcher/target/release/Pester-UI-Patcher.exe
cargo build --release --manifest-path tools/pester-ui-patcher/Cargo.toml

# 7. 6sex Mod Manager -> manager/target/release/sixsex-mod-manager.exe
cargo build --release --manifest-path manager/Cargo.toml
```

The release workflow targets the repository running it. For local builds, set `SIXSEX_RELEASE_REPO` to your GitHub `owner/repo` before building the manager to override `mxft/6sex-framework`.

### Release builds

[CI](.github/workflows/ci.yml) runs the Windows test suites on pushes and pull requests to `main`. [Release](.github/workflows/release.yml) runs on version tags. Update the payload version, both manager version fields, lockfiles, catalog and patch notes before tagging. To retry from Actions, select the same tag. The workflow checks the tag against the source, tests a packaged install and refuses to replace a published release.

For local packaging, put the compiled DLLs, patchers and preset installer in `built/`. The gesture audio is a separate release asset. Use the commands below from the repository root with GitHub CLI installed.

```powershell
gh release download v0.33.0 --repo 0x000NULL/vicehook -p ViceHook-0.33.0-windows-x64.zip -O vicehook.zip
gh release download v0.7.87 --repo mxft/6sex-framework -p gesture-audio-v1.zip
$env:SIXSEX_GESTURE_AUDIO = Join-Path $PWD 'mods/intimacy/gesture-audio'
Expand-Archive gesture-audio-v1.zip -DestinationPath $env:SIXSEX_GESTURE_AUDIO
./tools/package-release.ps1 -Version 0.7.87 -ManagerVersion 0.3.87
```

The packaging script verifies ViceHook, embeds the package catalog in the manager and writes release files to `dist/`.

---

## The Settings File (`mods.ini`)

Mod Settings saves its choices to `mods.ini` in your launcher root folder (the folder above `bin\larp.exe` on LARP, unless you set `SIXSEX_MODS_INI`). You can edit it while the game is closed:

```ini
; Mod Settings (pause menu > Mod Settings). 1 = on, 0 = off. Written by the game.

; Custom Radio & Free Spotify
custom_radio.on = 1

; Undress, Character Swap & Wardrobe
undress.on = 1
wardrobe.mv_tab = 1

; Car Trunk Wardrobe
car_wardrobe.enabled = 1

; Classic Mode
classic_mode.free_combat = 1
classic_mode.free_karma = 1

; First Person
first_person.enabled = 1

; Chainsaw Weapon (WIP)
chainsaw.on = 1
chainsaw.auto_grant = 1
chainsaw.vfx = 1
chainsaw.rumble = 1
chainsaw.ds_triggers = 1
```

### Environment Variables

| Variable | Effect |
| --- | --- |
| `SIXSEX_PAUSE_ENTRIES=0` | Leaves the pause menu untouched (no new entries). |
| `SIXSEX_MODS_INI=<path>` | Custom path for `mods.ini`. |

---

## Writing a Mod

Any mod that registers switches or choices gets its own tab in **Mod Settings**:

```rust
use std::sync::atomic::{AtomicBool, Ordering};
use sixsex_mods::switches::{register, Switch};

static ON: AtomicBool = AtomicBool::new(false);

pub fn install(base: usize) {
    // ... verify bytes and place hooks ...
    register(Switch {
        group: "My Mod",                 // tab name in Mod Settings
        key: "my_mod.on",                // unique mods.ini key
        label: "Enabled",
        help: "What this switch does, in one line.",
        get: || ON.load(Ordering::Acquire),
        set: |on| ON.store(on, Ordering::Release),
    });
}
```

`register` immediately applies the saved `mods.ini` value so the mod starts in the exact state the player left it.

To distribute a standalone plugin DLL that works with the universal loader, compile a `cdylib` exporting:

```rust
#[unsafe(no_mangle)]
pub extern "C" fn sixsex_mod_init(base: usize, tls_index: u32) {
    // Runs on the title's main thread right before the title's entry point executes.
}
```

and drop the `.dll` into `<launcher folder>\bin\mods\` on LARP.

---

## How It Works (Short Version)

- **`loader/` (`xinput1_4.dll`)**: Forwards all XInput calls to `<System32>\xinput1_4.dll` and swaps only the host runner's (`larp.exe`) IAT slot for `LoadLibraryExW` to detect the mapped title image, capture its static TLS index before redirection, and arm a one-shot entry trampoline that loads `sixsex_mods.dll` (and `mods\*.dll`) right before the title executes its first instruction.
- **`src/pause_entries.rs` & `src/native_screen.rs`**: Clones the stock Settings pause entry with the title's own widget clone routine (safely clearing shared lists to prevent double-frees), detects focus when launched, and populates native tabs, toggles, and choice sliders directly from registered mods.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE). The shared ViceHook runtime is distributed separately under its [MIT license](https://github.com/0x000NULL/vicehook/blob/v0.33.0/LICENSE). The bundle includes its license and third-party notices under `mods\ViceHook-licenses\`.
