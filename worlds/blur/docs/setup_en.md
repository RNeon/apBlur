# Blur Archipelago Setup & Usage Guide

This guide walks through installing **apBlur** and connecting **Blur (PC, Patch 1.2)** to an **[Archipelago](https://archipelago.gg/)** multiworld session.

---

## 1. Requirements

- **Blur for PC (Patch 1.2):**
  - `blur_ap.dll` requires the PC version updated to Patch 1.2 (`Blur.exe`).
  - Using a clean game installation dedicated to Single Player and a fresh save profile is recommended (back up your original save beforehand if you want to keep prior progress).
  - **Important (Do not mix with Amax-Emu Online):** Even though this mod uses Amax's offline Lua loader, **do not install or use it alongside the Amax-Emu online multiplayer client** or in online *Blur* matches (it is strictly for offline Single Player Career and would be considered cheating online).
- **Archipelago `0.6.6` or newer** installed on your PC.
- Both files from the **[Releases](https://github.com/RNeon/apBlur/releases)** page:
  1. **`blur.apworld`**
  2. **`Blur_Archipelago_Mod.zip`**

---

## 2. Install the APWorld & Configure Your YAML

1. Copy `blur.apworld` into your Archipelago `custom_worlds` directory (e.g., `C:\ProgramData\Archipelago\custom_worlds\blur.apworld`).
2. Open **Archipelago Launcher** and use **Options Creator** (selecting **Blur**) or click **Generate Template Settings** to create `Players/Templates/Blur.yaml`.
3. Set your `name` (e.g., `Player1`) and adjust your session options (`lights_for_showdown`, `bosses_for_showdown`, `boss_check_count`, `randomize_events`, power-up/slot locks, traps, `death_link`, or the **Extras** group with `skip_tutorials` and `mystery_pickups`). Each option is documented directly inside the generated YAML.

---

## 3. Install the Mod into Your Blur Folder (2 Steps)

1. **Extract `Blur_Archipelago_Mod.zip`** directly into your `Blur` root folder (next to `Blur.exe`).
2. **Run `Install_apBlur.bat`**.
   - Downloads the 7 offline Lua loader files (`d3d9.dll`, `lua5.1.dll`, `lua_hooks.asi`, `init.luac`, `init.lua`, `loader.lua`, and `fps.lua`) from **Amax-Emu**'s official repository, enables the 4GB Large Address Aware (LAA) flag on `Blur.exe` (saving `Blur.exe.bak`), and creates `amax\plugins\archipelago\connection.cfg` if needed.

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

*(For manual installation without running the `.bat`: download `amax_client_files.zip` from [Amax-Emu/amax_emu_files](https://github.com/Amax-Emu/amax_emu_files), copy those 7 files next to `Blur.exe` while keeping `amax/plugins/plugins.lua` from `Blur_Archipelago_Mod.zip`, and enable the 4GB LAA flag on `Blur.exe`).*

---

## 4. Connecting to an Archipelago Server

Connect directly without external bridge clients using either method:

### Method 1 — `connection.cfg` + `F4` Hotkey

Edit `amax/plugins/archipelago/connection.cfg`:

```ini
# apBlur - Archipelago Connection Config
server=archipelago.gg:38281
slot=Player1
password=
auto_connect=1
debug_hotkeys=0
```

- With `auto_connect=1`, *Blur* connects automatically on startup.
- If you edit `connection.cfg` while the game is open, save it and press **`F4`** to reconnect.

### Method 2 — In-Game Account Login Screen

1. On Blur's in-game online account login screen, enter in **Username**:

   ```text
   Slot@host:port
   ```

   Local example: `Player1@localhost:38281` · Hosted example: `Player1@archipelago.gg:51234`
2. Enter the room password in **Password** (leave blank or type `-` if none).
3. Submit the login — `apBlur` saves your settings to `connection.cfg` and connects.

---

## 5. Logs & Uninstallation

- Connection and gameplay logs are saved to `amax/log/apblur.log`.
- Run **`Uninstall_apBlur.bat`** anytime to cleanly remove the mod files from your Blur folder.

Full contents of `Uninstall_apBlur.bat`:

```bat
@echo off
setlocal
cd /d "%~dp0"

echo ============================================================
echo   apBlur - Clean Uninstaller (Restores Vanilla Blur Folder)
echo ============================================================
echo.

for %%F in (
    "d3d9.dll"
    "lua5.1.dll"
    "apblur_loader_manifest.json"
    "amax\dlls\lua_hooks.asi"
    "amax\init.luac"
    "amax\init.lua"
    "amax\loader.lua"
    "amax\plugins\fps\fps.lua"
    "amax\plugins\plugins.lua"
    "amax\plugins\archipelago\init.lua"
    "amax\plugins\archipelago\hud_banner.lua"
    "amax\plugins\archipelago\catalog.lua"
    "amax\plugins\archipelago\blur_ap.dll"
    "amax\plugins\archipelago\icons\apIcon_fullcolor.png"
    "amax\plugins\archipelago\icons\apIcon_cyan.png"
    "amax\plugins\archipelago\icons\apIcon_gray.png"
) do (
    if exist "%%~F" (
        del /f /q "%%~F"
        echo   [REMOVED] %%~F
    )
)
if exist "amax\plugins\archipelago\icons" rmdir "amax\plugins\archipelago\icons" 2>nul

echo.
echo Note: amax\plugins\archipelago\connection.cfg and sessions\ were kept
echo       in case you reinstall later. Delete the amax\ folder to remove all data.
echo Nota: Se conservaron connection.cfg y sessions\ por si reinstalas despues.
echo       Borra la carpeta amax\ si deseas eliminar todos los datos.
echo.
pause
```
