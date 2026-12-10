"""Build blur.apworld and deploy it to local Archipelago + copy Lua mod files to Blur."""
from __future__ import annotations

import argparse
import shutil

from build_lua_catalog import build_lua_catalog
from build_release import build_apworld
from paths import REPO_ROOT, get_paths


def main() -> None:
    parser = argparse.ArgumentParser(description="Deploy apBlur locally for testing.")
    parser.add_argument(
        "--apworld-only",
        action="store_true",
        help="Only deploy blur.apworld to Archipelago/custom_worlds (do not touch Blur folder).",
    )
    args = parser.parse_args()

    blur_dir, ap_dir = get_paths()
    apworld_built = build_apworld()

    custom_worlds_dir = ap_dir / "custom_worlds"
    if custom_worlds_dir.exists():
        dst_apworld = custom_worlds_dir / "blur.apworld"
        shutil.copy2(apworld_built, dst_apworld)
        print(f"[OK] Deployed {dst_apworld}")
    else:
        print(f"[SKIP] Archipelago custom_worlds not found at {custom_worlds_dir}")

    if args.apworld_only:
        return

    build_lua_catalog()
    lua_src = REPO_ROOT / "game_mod" / "lua"
    if blur_dir.exists() and lua_src.exists():
        for src_file in sorted(lua_src.rglob("*")):
            if src_file.is_dir():
                continue
            rel = src_file.relative_to(lua_src)
            dst_file = blur_dir / rel
            dst_file.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src_file, dst_file)
            print(f"[OK] Deployed mod file -> {dst_file}")

    native_dll = (
        REPO_ROOT
        / "game_mod"
        / "native"
        / "target"
        / "i686-pc-windows-msvc"
        / "release"
        / "blur_ap.dll"
    )
    if blur_dir.exists() and native_dll.exists():
        dst_dll = blur_dir / "amax" / "plugins" / "archipelago" / "blur_ap.dll"
        dst_dll.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(native_dll, dst_dll)
        print(f"[OK] Deployed native DLL -> {dst_dll}")


if __name__ == "__main__":
    main()
