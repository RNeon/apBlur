# Blur Archipelago Setup & Usage Guide

This guide walks you step by step through installing **apBlur** and connecting **Blur (PC, Patch 1.2)** to an **[Archipelago](https://archipelago.gg/)** multiworld session.

---

## 1. Requirements

- **Blur for PC (Patch 1.2 / DRM-free executable):**
  - The native `blur_ap.dll` module targets the official PC Patch 1.2 binary (`Blur.exe`, `13,738,496` bytes).
  - Starting on a clean Single Player save profile is recommended (back up your original save folder beforehand if you want to keep prior progress).
- **Archipelago `0.6.6` or newer** installed on your PC (to generate multiworlds, host a local server, or open the *Text Client*).
- Both release files from the **[Releases](https://github.com/RNeon/apBlur/releases)** page:
  1. **`blur.apworld`**
  2. **`Blur_Archipelago_Mod.zip`**

---

## 2. Install the APWorld & Configure Your YAML

1. Copy `blur.apworld` into your Archipelago `custom_worlds` directory (e.g., `C:\ProgramData\Archipelago\custom_worlds\blur.apworld`).
2. Open **Archipelago Launcher** and click **Generate Template Settings**.
3. Copy `Blur.yaml` from `Players/Templates` into `Players/`, rename it, and configure your options:
   - `name`: Your player slot alias in the multiworld (e.g., `Player1`).
   - `lights_for_showdown`: Number of multiworld Lights required to unlock the final Series 9 (*The Showdown*) One-on-One event. Series 1–9 open across 9 progressive steps (`0/9` through `8/9` of this goal), leaving a final Light step before the Showdown Boss.
   - `bosses_for_showdown`: Number of Rival Bosses (`0` to `8`, default `0`) that must also be defeated before the final Showdown race unlocks.
   - `boss_check_count`: Choose whether defeating each Rival Boss One-on-One (Series 1–8) awards **3 checks** (`three_rewards`, default: Victory, Boss Car Prize, Boss Mod Prize) or **8 checks** (`eight_lights`, matching the 8 Light icons on the UI card).
   - `mystery_pickups` *(Experimental)*: Replaces static track power-up pads with multiplayer-style shuffling random pads cycling across all 8 power-ups (`off` by default, `races_only` for Races and One-on-Ones, or `races_and_destruction` — **WARNING**: makes Destruction targets significantly harder). You can still only pick up power-ups you have unlocked in Archipelago.
   - `randomize_events`: Shuffles all 54 standard Single Player events across the 9 Career series while keeping each series' boss event in place.
   - `randomize_powerups`: Shuffles the 8 race power-ups into the multiworld pool.
   - `randomize_item_slots`: Starts you with **1 active item slot** and unlocks up to **3 slots** via `Progressive Item Slot`.
   - `include_boss_demands`: Includes all 36 Boss Demands (4 per series) as location checks.
   - `include_fan_ranks`: Includes Player Fan Status Ranks 2 through 25 as 24 location checks.
   - `include_fan_demands`: Includes up to 30 location checks for completing unique mid-race Track Fan Demands.
   - `starter_car_class`: Picks your precollected starter car from Class D (`class_d`) or any vehicle class (`any_class`).
   - `trap_chance`: Percentage chance for filler items to become in-race traps.
   - `death_link`: Synchronizes vehicle wrecks bidirectionally with other DeathLink players.

---

## 3. Install the Mod into Your Blur Folder (2 Steps)

1. **Extract all contents of `Blur_Archipelago_Mod.zip`** directly into your `Blur` root folder (next to `Blur.exe`).
2. **Double-click `Install_apBlur.bat`**.
   - The script automatically downloads the 7 required offline Lua hook loader files (`d3d9.dll`, `lua5.1.dll`, `lua_hooks.asi`, `init.luac`, `init.lua`, `loader.lua`, and `fps.lua`) from **Amax-Emu**'s official repository, enables the 4GB Large Address Aware (LAA) flag on `Blur.exe` (saving a backup as `Blur.exe.bak`), and creates `amax\plugins\archipelago\connection.cfg` if needed.

Full contents of `Install_apBlur.bat`:

```bat
@echo off
setlocal
cd /d "%~dp0"

echo ============================================================
echo   apBlur - Offline Loader Installer (Blur PC v1.2)
echo ============================================================
echo.

if not exist "Blur.exe" (
    echo [ERROR] Blur.exe was not found in this folder!
    echo         No se encontro Blur.exe en esta carpeta!
    echo.
    echo Extract Blur_Archipelago_Mod.zip directly next to Blur.exe and try again.
    echo Extrae Blur_Archipelago_Mod.zip directamente junto a Blur.exe e intentalo de nuevo.
    echo.
    pause
    exit /b 1
)

echo [1/4] Downloading official Amax-Emu offline Lua loader...
echo       Source: https://github.com/Amax-Emu/amax_emu_files
echo.

powershell -NoProfile -ExecutionPolicy Bypass -Command ^
    "$ErrorActionPreference = 'Stop';" ^
    "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12;" ^
    "$url = 'https://raw.githubusercontent.com/Amax-Emu/amax_emu_files/main/amax_client_files.zip';" ^
    "$tmpZip = Join-Path $env:TEMP 'apblur_amax_loader.zip';" ^
    "$tmpDir = Join-Path $env:TEMP 'apblur_amax_extracted';" ^
    "Invoke-WebRequest -Uri $url -OutFile $tmpZip -UseBasicParsing;" ^
    "if (Test-Path $tmpDir) { Remove-Item -Recurse -Force $tmpDir };" ^
    "Expand-Archive -Path $tmpZip -DestinationPath $tmpDir -Force;" ^
    "$files = @('d3d9.dll','lua5.1.dll','amax/dlls/lua_hooks.asi','amax/init.luac','amax/init.lua','amax/loader.lua','amax/plugins/fps/fps.lua');" ^
    "foreach ($f in $files) {" ^
    "    $src = Join-Path $tmpDir ($f -replace '/','\');" ^
    "    $dst = Join-Path (Get-Location) ($f -replace '/','\');" ^
    "    $parent = Split-Path -Parent $dst;" ^
    "    if (!(Test-Path $parent)) { New-Item -ItemType Directory -Force -Path $parent | Out-Null };" ^
    "    Copy-Item -Path $src -Destination $dst -Force;" ^
    "    Write-Host ('  [OK] ' + $f);" ^
    "};" ^
    "Remove-Item -Force $tmpZip -ErrorAction SilentlyContinue;" ^
    "Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue;"

if errorlevel 1 (
    echo.
    echo [ERROR] Download or extraction failed. Check your internet connection.
    echo         Fallo la descarga o extraccion. Revisa tu conexion a internet.
    echo.
    pause
    exit /b 1
)

echo.
echo [2/4] Enabling 4GB Large Address Aware (LAA) flag on Blur.exe...
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
    "$ErrorActionPreference = 'Stop';" ^
    "$exePath = Join-Path (Get-Location) 'Blur.exe';" ^
    "$bakPath = Join-Path (Get-Location) 'Blur.exe.bak';" ^
    "$bytes = [System.IO.File]::ReadAllBytes($exePath);" ^
    "$peOff = [System.BitConverter]::ToInt32($bytes, 0x3C);" ^
    "$sig = [System.BitConverter]::ToUInt32($bytes, $peOff);" ^
    "if ($sig -ne 0x00004550) { throw 'Invalid PE signature on Blur.exe' };" ^
    "$charsOff = $peOff + 22;" ^
    "$chars = [System.BitConverter]::ToUInt16($bytes, $charsOff);" ^
    "if (($chars -band 0x0020) -eq 0) {" ^
    "    if (!(Test-Path $bakPath)) { Copy-Item -Path $exePath -Destination $bakPath -Force };" ^
    "    $newChars = [uint16]($chars -bor 0x0020);" ^
    "    $newBytes = [System.BitConverter]::GetBytes($newChars);" ^
    "    $bytes[$charsOff] = $newBytes[0];" ^
    "    $bytes[$charsOff + 1] = $newBytes[1];" ^
    "    [System.IO.File]::WriteAllBytes($exePath, $bytes);" ^
    "    Write-Host ('  [OK] Patched Blur.exe LAA 4GB flag (0x' + $chars.ToString('X4') + ' -> 0x' + $newChars.ToString('X4') + ', backup saved as Blur.exe.bak)');" ^
    "} else {" ^
    "    Write-Host ('  [OK] Blur.exe already has LAA 4GB flag enabled (0x' + $chars.ToString('X4') + ')');" ^
    "};"

echo.
echo [3/4] Checking Archipelago connection config...
if not exist "amax\plugins\archipelago" mkdir "amax\plugins\archipelago"
if not exist "amax\plugins\archipelago\connection.cfg" (
    (
        echo # apBlur - Archipelago Connection Config
        echo # Edit server/slot/password below ^(or press F4 in-game to reconnect^).
        echo server=localhost:38281
        echo slot=Player1
        echo password=
        echo auto_connect=1
        echo debug_hotkeys=0
    ) > "amax\plugins\archipelago\connection.cfg"
    echo   [OK] Created amax\plugins\archipelago\connection.cfg
) else (
    echo   [OK] Existing amax\plugins\archipelago\connection.cfg preserved
)

echo.
echo [4/4] Installation complete! / Instalacion completada!
echo   - Edit your slot ^& server in: amax\plugins\archipelago\connection.cfg
echo   - Or type Slot@host:port on Blur's in-game login screen.
echo.
pause
```

*(If you prefer manual installation without running the `.bat`, download `amax_client_files.zip` from [Amax-Emu/amax_emu_files](https://github.com/Amax-Emu/amax_emu_files), copy those exact 7 files next to `Blur.exe`, and keep `amax/plugins/plugins.lua` from `Blur_Archipelago_Mod.zip`).*

---

## 4. Connecting to an Archipelago Server

**apBlur** embeds a native WebSocket client inside `blur_ap.dll` (`ws://` local and `wss://` for `archipelago.gg`), so no external bridge client is needed. Choose either method:

### Method 1 — `connection.cfg` + `F4` Hotkey

Open `amax/plugins/archipelago/connection.cfg` in Notepad:

```ini
# apBlur - Archipelago Connection Config
server=archipelago.gg:38281
slot=Player1
password=
auto_connect=1
debug_hotkeys=0
```

- With `auto_connect=1`, *Blur* connects automatically on startup.
- If you edit `connection.cfg` while the game is running, save the file and press **`F4`** in-game to reconnect immediately.

### Method 2 — In-Game Account Login Screen

1. On Blur's in-game online account login screen, the **Username** field supports up to **255 characters** (automatically scaling the font to fit long addresses) and comes pre-filled with your current config:

   ```text
   Slot@host:port
   ```

   Local example: `Player1@localhost:38281` · Hosted example: `Player1@archipelago.gg:51234`
2. Enter the room password in **Password** (leave it blank or type `-` if there is no password).
3. Submit the login — `apBlur` saves your details to `connection.cfg`, connects to Archipelago, and displays your **Archipelago Slot Name** as your player name across Blur.

---

## 5. Gameplay Notes & Uninstallation

- **Menu & In-Race Notifications:** Dynamic banners render both across frontend menus / post-race screens and on the 3D race HUD whenever checks are sent or items and traps arrive.
- **Bosses & Victory:** Series 1–8 bosses require unlocking that series via Lights plus its `Boss Pass`. Series 9 (*The Showdown*) unlocks once you collect `lights_for_showdown` Lights, and winning it sends your Victory Goal automatically.
- **Logs & Clean Uninstall:** Diagnostic logs are written to `amax/log/apblur.log`. Run **`Uninstall_apBlur.bat`** anytime to cleanly remove the mod and loader files from your Blur folder.
