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
