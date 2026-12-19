# Guía de Instalación y Uso de Blur para Archipelago

Esta guía explica paso a paso cómo instalar y conectar **Blur (PC, Parche 1.2)** a una sesión multiworld de **[Archipelago](https://archipelago.gg/)** usando **apBlur**.

---

## 1. Requisitos Previos

- **Blur para PC (Parche 1.2 / ejecutable sin DRM):**
  - El módulo nativo `blur_ap.dll` está calibrado para el ejecutable oficial de PC v1.2 (`Blur.exe`, `13,738,496` bytes).
  - Se recomienda iniciar con un perfil o guardado limpio del modo Un Jugador (haz una copia de seguridad de tu guardado original si deseas conservarlo).
- **Archipelago `0.6.6` o superior** instalado en tu equipo (para generar partidas, alojar un servidor local o abrir el *Text Client*).
- Los dos paquetes de la página **[Releases](https://github.com/RNeon/apBlur/releases)** del repositorio:
  1. **`blur.apworld`**
  2. **`Blur_Archipelago_Mod.zip`**

---

## 2. Instalar el APWorld y Generar tu Configuración (YAML)

1. Copia `blur.apworld` dentro de la carpeta `custom_worlds` de tu instalación de Archipelago (por ejemplo, `C:\ProgramData\Archipelago\custom_worlds\blur.apworld`).
2. Abre **Archipelago Launcher** y selecciona **Generate Template Settings**.
3. Copia `Blur.yaml` desde `Players/Templates` hacia tu carpeta `Players/`, cámbiale el nombre y ajusta tus opciones:
   - `name`: Tu alias en el multiworld (por ejemplo, `Player1`).
   - `lights_for_showdown`: Cantidad de Luces recibidas para desbloquear el duelo final Uno contra Uno de la Serie 9 (*The Showdown*). Las Series 1 a 9 se abren en 9 escalones (`0/9` a `8/9` de este número), dejando un último escalón entre la Serie 9 y la carrera final.
   - `bosses_for_showdown`: Cantidad de Jefes Rivales (`0` a `8`, por defecto `0`) que también debes vencer para desbloquear la carrera final (*The Showdown*).
   - `boss_check_count`: Elige si vencer cada Uno contra Uno de Jefe (Series 1 a 8) entrega **3 checks** (`three_rewards`, por defecto: victoria, auto y mod) u **8 checks** (`eight_lights`, las 8 luces de la interfaz).
   - `mystery_pickups` *(Experimental)*: Reemplaza los potenciadores fijos de la pista por paneles giratorios aleatorios estilo multijugador que rotan entre los 8 potenciadores del juego (`off` por defecto, `races_only` para Carreras y Uno contra Uno, o `races_and_destruction` con **ADVERTENCIA** de dificultad alta al incluir Destrucción). El jugador sigue pudiendo recoger únicamente los potenciadores que haya desbloqueado en Archipelago.
   - `randomize_events`: Mezcla las 54 pruebas estándar entre las 9 series del modo Carrera (manteniendo fijo el jefe de cada serie).
   - `randomize_powerups`: Añade los 8 potenciadores de carrera al pool del multiworld.
   - `randomize_item_slots`: Inicias con **1 slot** de inventario activo y desbloqueas hasta **3 slots** mediante `Progressive Item Slot`.
   - `include_boss_demands`: Añade las 36 Exigencias de Enfrentamiento (4 por serie) como ubicaciones (*checks*).
   - `include_fan_ranks`: Añade los niveles de Estatus de Fans del jugador (Rangos 2 al 25) como 24 ubicaciones.
   - `include_fan_demands`: Añade hasta 30 ubicaciones por completar Exigencias de Fans únicas en las pistas.
   - `starter_car_class`: Elige si tu auto inicial preasignado es de Clase D (`class_d`) o de cualquier clase (`any_class`).
   - `trap_chance`: Probabilidad porcentual de reemplazar objetos de relleno por trampas en carrera.
   - `death_link`: Sincroniza destrucciones del vehículo con otros jugadores que usen DeathLink.

---

## 3. Instalar el Mod en la Carpeta de Blur (2 Pasos)

1. **Extrae todo el contenido de `Blur_Archipelago_Mod.zip`** directamente en la carpeta raíz del juego (donde se encuentra `Blur.exe`).
2. **Haz doble clic en `Install_apBlur.bat`**.
   - El script descargará automáticamente desde el repositorio oficial de **Amax-Emu** los 7 archivos necesarios del cargador Lua offline (`d3d9.dll`, `lua5.1.dll`, `lua_hooks.asi`, `init.luac`, `init.lua`, `loader.lua` y `fps.lua`), activará la bandera de memoria de 4 GB (*Large Address Aware*) en `Blur.exe` (guardando una copia en `Blur.exe.bak`) y creará `amax\plugins\archipelago\connection.cfg` si aún no existe.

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

*(Si prefieres no ejecutar el `.bat`, basta con descargar `amax_client_files.zip` desde [Amax-Emu/amax_emu_files](https://github.com/Amax-Emu/amax_emu_files), copiar esos mismos 7 archivos junto a `Blur.exe` y asegurarte de no sobrescribir `amax/plugins/plugins.lua` de `Blur_Archipelago_Mod.zip`).*

---

## 4. Conectarse al Servidor de Archipelago

**apBlur** integra su propio cliente WebSocket nativo dentro de `blur_ap.dll` (`ws://` local y `wss://` para `archipelago.gg`), sin requerir clientes puente externos. Tienes **dos métodos**:

### Método 1 — Archivo `connection.cfg` + Tecla `F4`

Edita `amax/plugins/archipelago/connection.cfg` con el Bloc de notas:

```ini
# apBlur - Archipelago Connection Config
server=archipelago.gg:38281
slot=Player1
password=
auto_connect=1
debug_hotkeys=0
```

- Con `auto_connect=1`, *Blur* se conectará automáticamente al llegar al menú de inicio.
- Si editas `connection.cfg` con el juego abierto, guárdalo y presiona **`F4`** para reconectar al instante.

### Método 2 — Desde la Pantalla de Login dentro del Juego

1. En la pantalla de inicio de sesión de cuenta dentro de *Blur*, el campo **Nombre de usuario** admite hasta **255 caracteres** (auto-ajustando el tamaño del texto mientras escribes) y viene prellenado con tu configuración actual:

   ```text
   Slot@servidor:puerto
   ```

   Ejemplo local: `Player1@localhost:38281` · Ejemplo online: `Player1@archipelago.gg:51234`
2. Escribe la contraseña de la sala en **Contraseña** (puedes dejarlo vacío o escribir `-` si la sala no tiene contraseña).
3. Al iniciar sesión, `apBlur` guardará los datos en `connection.cfg`, conectará con Archipelago y mostrará tu **nombre de Slot** como nombre del jugador dentro de *Blur*.

---

## 5. Notas Rápidas de Juego y Desinstalación

- **Notificaciones en Menús y Carrera:** Verás banners dinámicos tanto en los menús y pantallas post-carrera como en el HUD 3D durante la carrera cada vez que envíes checks o recibas objetos y trampas.
- **Jefes y Victoria:** Los jefes de las Series 1 a 8 requieren desbloquear la serie por Luces + su `Boss Pass`. El duelo final de la Serie 9 (*The Showdown*) se desbloquea al alcanzar `lights_for_showdown` y ganarlo envía automáticamente la meta de victoria al servidor.
- **Diagnóstico y Desinstalación:** El registro detallado de red y eventos se guarda en `amax/log/apblur.log`. Para desinstalar el mod limpiamente y dejar la carpeta del juego original, ejecuta **`Uninstall_apBlur.bat`**.
