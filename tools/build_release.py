"""Package blur.apworld and Blur_Archipelago_Mod.zip into dist/ for GitHub Releases."""
from __future__ import annotations

import zipfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DIST_DIR = REPO_ROOT / "dist"


def build_apworld() -> Path:
    DIST_DIR.mkdir(parents=True, exist_ok=True)
    apworld_path = DIST_DIR / "blur.apworld"
    world_src = REPO_ROOT / "worlds" / "blur"

    with zipfile.ZipFile(apworld_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for file_path in sorted(world_src.rglob("*")):
            if file_path.is_dir() or "__pycache__" in file_path.parts or file_path.suffix == ".pyc":
                continue
            arcname = Path("blur") / file_path.relative_to(world_src)
            zf.write(file_path, arcname.as_posix())

    return apworld_path


from build_lua_catalog import build_lua_catalog


def build_mod_zip() -> Path:
    build_lua_catalog()
    DIST_DIR.mkdir(parents=True, exist_ok=True)
    mod_zip_path = DIST_DIR / "Blur_Archipelago_Mod.zip"
    lua_src = REPO_ROOT / "game_mod" / "lua"
    installer_src = REPO_ROOT / "game_mod" / "installer"

    with zipfile.ZipFile(mod_zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        if installer_src.exists():
            for bat_path in sorted(installer_src.glob("*.bat")):
                zf.write(bat_path, bat_path.name)

        if lua_src.exists():
            for file_path in sorted(lua_src.rglob("*")):
                if file_path.is_dir():
                    continue
                arcname = file_path.relative_to(lua_src)
                zf.write(file_path, arcname.as_posix())

        native_dll = (
            REPO_ROOT
            / "game_mod"
            / "native"
            / "target"
            / "i686-pc-windows-msvc"
            / "release"
            / "blur_ap.dll"
        )
        if native_dll.exists():
            zf.write(native_dll, "amax/plugins/archipelago/blur_ap.dll")

    return mod_zip_path


def main() -> None:
    apworld = build_apworld()
    mod_zip = build_mod_zip()
    print(f"Built {apworld} ({apworld.stat().st_size} bytes)")
    print(f"Built {mod_zip} ({mod_zip.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
