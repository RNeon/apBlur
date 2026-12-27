# Guía de Instalación y Uso de Blur para Archipelago

Esta guía explica paso a paso cómo instalar y conectar **Blur (PC, Parche 1.2)** a una sesión de **[Archipelago](https://archipelago.gg/)** usando **apBlur**.

---

## 1. Requisitos Previos

- **Blur para PC (Parche 1.2):**
  - El módulo `blur_ap.dll` requiere la versión de PC actualizada al Parche 1.2 (`Blur.exe`).
  - Se recomienda usar una instalación limpia dedicada al modo Un Jugador y un perfil de guardado nuevo (respalda tu guardado original si deseas conservarlo).
  - **Importante (No mezclar con Amax-Emu Online):** A pesar de utilizar el cargador base offline de Amax, **no debes instalar ni usar este mod junto con el cliente online de Amax-Emu** ni en partidas multijugador en línea de *Blur* (no está diseñado para partidas online y se consideraría trampa).
- **Archipelago `0.6.6` o superior** instalado en tu equipo.
- Los dos archivos de la página **[Releases](https://github.com/RNeon/apBlur/releases)**:
  1. **`blur.apworld`**
  2. **`Blur_Archipelago_Mod.zip`**

---

## 2. Instalar el APWorld y Configurar tu YAML

1. Copia `blur.apworld` dentro de la carpeta `custom_worlds` de tu instalación de Archipelago (por ejemplo, `C:\ProgramData\Archipelago\custom_worlds\blur.apworld`).
2. Abre **Archipelago Launcher** y usa **Options Creator** (seleccionando **Blur**) o haz clic en **Generate Template Settings** para generar `Players/Templates/Blur.yaml`.
3. Ajusta tu `name` (por ejemplo, `Player1`) y las opciones de la partida (meta de Luces y Jefes en `lights_for_showdown` / `bosses_for_showdown`, checks por jefe `boss_check_count`, mezcla de eventos `randomize_events`, potenciadores, slots, trampas, `death_link` o el apartado **Extras** con `skip_tutorials` y `mystery_pickups`). Cada opción incluye su descripción directamente en el YAML generado.

---

## 3. Instalar el Mod en la Carpeta de Blur (2 Pasos)

1. **Extrae el contenido de `Blur_Archipelago_Mod.zip`** directamente en la carpeta raíz del juego (junto a `Blur.exe`).
2. **Ejecuta `Install_apBlur.bat`**.
   - Descarga desde el repositorio oficial de **Amax-Emu** los 7 archivos del cargador Lua offline (`d3d9.dll`, `lua5.1.dll`, `lua_hooks.asi`, `init.luac`, `init.lua`, `loader.lua` y `fps.lua`), activa la bandera de memoria de 4 GB (*Large Address Aware*) en `Blur.exe` (creando `Blur.exe.bak`) y genera `amax\plugins\archipelago\connection.cfg` si no existe.

Código completo de `Install_apBlur.bat`:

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

*(Para instalación manual sin `.bat`: descarga `amax_client_files.zip` desde [Amax-Emu/amax_emu_files](https://github.com/Amax-Emu/amax_emu_files), copia esos 7 archivos junto a `Blur.exe` sin sobrescribir `amax/plugins/plugins.lua` de `Blur_Archipelago_Mod.zip`, y habilita LAA 4GB en `Blur.exe`).*

---

## 4. Conectarse al Servidor de Archipelago

Puedes conectarte sin clientes externos usando cualquiera de estos dos métodos:

### Método 1 — Archivo `connection.cfg` + Tecla `F4`

Edita `amax/plugins/archipelago/connection.cfg`:

```ini
# apBlur - Archipelago Connection Config
server=archipelago.gg:38281
slot=Player1
password=
auto_connect=1
debug_hotkeys=0
```

- Con `auto_connect=1`, *Blur* conecta automáticamente al iniciar.
- Si editas `connection.cfg` con el juego abierto, guárdalo y pulsa **`F4`** para reconectar.

### Método 2 — Pantalla de Login dentro del Juego

1. En la pantalla de login de cuenta dentro de *Blur*, escribe en **Nombre de usuario**:

   ```text
   Slot@servidor:puerto
   ```

   Ejemplo local: `Player1@localhost:38281` · Ejemplo online: `Player1@archipelago.gg:51234`
2. Escribe la contraseña de la sala en **Contraseña** (déjalo vacío o escribe `-` si no tiene).
3. Al confirmar, `apBlur` guardará los datos en `connection.cfg` y conectará la sesión.

---

## 5. Diagnóstico y Desinstalación

- El registro de conexión y eventos se guarda en `amax/log/apblur.log`.
- Para desinstalar el mod limpiamente, ejecuta **`Uninstall_apBlur.bat`**.

Código completo de `Uninstall_apBlur.bat`:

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
