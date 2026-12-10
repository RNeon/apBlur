# Blur Archipelago Setup & Usage Guide

This guide walks you step by step through setting up **Blur (PC, Patch 1.2)** to play an **[Archipelago](https://archipelago.gg/)** multiworld session with **apBlur**.

---

## 1. Requirements

- **Blur for PC (Patch 1.2 / DRM-free executable):**
  - The native `blur_ap.dll` module targets the official PC Patch 1.2 executable (`Blur.exe`, `13,738,496` bytes).
  - Starting on a clean Single Player save profile is recommended (back up your original save directory beforehand if you want to keep prior progress).
- **Archipelago `0.6.6` or newer** installed on your PC (used to generate multiworlds, host a local server, or open the *Text Client* if desired).
- Both release packages from this repository's **[Releases](../../releases)** page:
  1. `blur.apworld`
  2. `Blur_Archipelago_Mod.zip`
- The offline Lua hook loader base files from **Amax-Emu** (`amax_client_files.zip` from [Amax-Emu/amax_emu_files](https://github.com/Amax-Emu/amax_emu_files)).

---

## 2. Install the APWorld & Configure Your YAML

1. Copy `blur.apworld` into your Archipelago `custom_worlds` directory (for example, `C:\ProgramData\Archipelago\custom_worlds\blur.apworld`).
2. Open **Archipelago Launcher** and click **Generate Template Settings**.
3. Copy `Blur.yaml` from `Players/Templates` into `Players/`, rename it, and customize your options:
   - `name`: Your player slot alias in the multiworld (e.g., `Neon`).
   - `lights_for_showdown`: Number of multiworld Lights required to unlock the final Series 9 (*The Showdown*) One-on-One event. Series 2 through 9 unlock progressively in proportion to this goal.
   - `randomize_events`: Shuffles all 54 standard Single Player events across the 9 Career series while keeping each series' One-on-One boss event in place.
   - `randomize_powerups`: Shuffles the 8 race power-ups into the multiworld pool (locked power-ups cannot be picked up on track until unlocked).
   - `randomize_item_slots`: Starts you with **1 active item slot** and unlocks up to **3 slots** via `Progressive Item Slot` items.
   - `include_boss_demands`: Adds all 36 Boss Demands (4 per series) as location checks.
   - `include_fan_ranks`: Adds Player Fan Status Ranks 2 through 25 as 24 location checks.
   - `include_fan_demands`: Adds up to 30 location checks for completing unique mid-race Track Fan Demands.
   - `starter_car_class`: Chooses whether your precollected starting vehicle comes from Class D (`class_d`) or any vehicle class (`any_class`).
   - `trap_chance`: Percentage chance for filler items to become in-race traps.
   - `death_link`: Synchronizes vehicle wrecks bidirectionally with other DeathLink players.

---

## 3. Install the Lua Hook Loader & Mod into Blur

### Option A — Automated Loader Setup (if you cloned this repository with Python 3.10+)

Run from the repository root:

```powershell
$env:BLUR_PATH = "D:\Path\To\Blur"
python tools/setup_loader.py --install
```

Then extract `Blur_Archipelago_Mod.zip` directly into the game root folder next to `Blur.exe` (confirm overwriting `amax/plugins/plugins.lua`).

### Option B — Manual Setup (no Python required)

1. From **Amax-Emu**'s `amax_client_files.zip`, copy only the offline Lua hook files into your `Blur` root directory (next to `Blur.exe`):
   - `d3d9.dll`
   - `lua5.1.dll`
   - `amax/dlls/lua_hooks.asi`
   - `amax/init.luac`
   - `amax/init.lua`
   - `amax/loader.lua`
   - `amax/plugins/fps/fps.lua`
2. Extract **`Blur_Archipelago_Mod.zip`** into that same `Blur` root folder, overwriting `amax/plugins/plugins.lua` when prompted.
3. Confirm the following files are in place:
   - `amax/plugins/plugins.lua`
   - `amax/plugins/archipelago/init.lua`
   - `amax/plugins/archipelago/hud_banner.lua`
   - `amax/plugins/archipelago/catalog.lua`
   - `amax/plugins/archipelago/blur_ap.dll`

---

## 4. Connecting to an Archipelago Server

**apBlur** embeds a native background WebSocket client directly inside `blur_ap.dll` (supporting both `ws://` for local servers and `wss://` for `archipelago.gg` rooms), so no external bridge client is required. You can connect in **two ways**:

### Method 1 — `connection.cfg` + `F4` Hotkey

On first launch (or manually beforehand), edit:

`amax/plugins/archipelago/connection.cfg`

```ini
# apBlur — Archipelago Connection Config
server=archipelago.gg:38281
slot=Neon
password=
auto_connect=1
debug_hotkeys=0
```

- When `auto_connect=1`, *Blur* connects automatically as soon as it reaches the login or Single Player menu.
- If you edit `connection.cfg` while the game is running, save the file and press **`F4`** in-game to reconnect immediately.

### Method 2 — In-Game Account Login Screen

1. On Blur's in-game online account login screen, enter your slot and server address in the **Username** field formatted as:
   ```text
   Slot@host:port
   ```
   Local example: `Neon@localhost:38281`  
   Hosted example: `Neon@archipelago.gg:51234`
2. Enter the room password in the **Password** field (or enter `-` / `none` if the room has no password).
3. Submit the login — `apBlur` intercepts the request, saves your details to `connection.cfg`, connects to Archipelago, and transitions straight to Single Player.

---

## 5. In-Game Randomizer Behavior

- **Menu & In-Race Notifications:** Dynamic banners appear both across frontend menus / post-race award screens and on the 3D race HUD whenever checks are sent or items and traps arrive.
- **Garage & Series Unlocks:** Your garage locks exclusively to your precollected starter car plus vehicles received from the multiworld. The top status bar displays `Received AP Lights / Showdown Goal`.
- **Rival One-on-One Events:** Facing the boss in Series 1–8 requires unlocking that series via Lights and receiving its corresponding `Boss Pass`. The final Series 9 (*The Showdown*) One-on-One unlocks once you reach `lights_for_showdown`, and winning it automatically sends your Victory Goal to Archipelago.
- **Queued Traps:** Traps received while browsing menus are queued safely and fire during your next active race (after a post-launch grace period and with cooldown spacing between traps).

---

## 6. Troubleshooting & Uninstallation

- **Diagnostic Log:** Check `amax/log/apblur.log` inside your Blur directory to inspect WebSocket status, slot options, and sent checks.
- **Per-Room Session State:** Consumed item indices (fan bonuses and traps) and completed unique Track Fan Demand keys are persisted per room in `amax/plugins/archipelago/sessions/` so reconnecting never replays old traps.
- **Clean Uninstall:** Run `python tools/setup_loader.py --uninstall` (or delete `d3d9.dll`, `lua5.1.dll`, and the `amax/` folder) to restore a clean vanilla installation.
