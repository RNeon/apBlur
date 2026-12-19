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
