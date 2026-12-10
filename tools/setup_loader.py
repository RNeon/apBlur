"""Install or cleanly uninstall the minimal offline Lua hook loader into local Blur directory.

Only installs the offline Direct3D9 + Lua 5.1 hook files from Amax-Emu (`d3d9.dll`,
`lua5.1.dll`, `amax/dlls/lua_hooks.asi`, `amax/init.luac`, `amax/init.lua`,
`amax/loader.lua`, and `amax/plugins/fps/fps.lua`) — omitting online auth/DNS/RPC DLLs.
"""
from __future__ import annotations

import argparse
import io
import json
import urllib.request
import zipfile
from pathlib import Path

from paths import get_paths

AMAX_CLIENT_ZIP_URL = (
    "https://raw.githubusercontent.com/Amax-Emu/amax_emu_files/main/amax_client_files.zip"
)

OFFLINE_LOADER_FILES = [
    "d3d9.dll",
    "lua5.1.dll",
    "amax/dlls/lua_hooks.asi",
    "amax/init.luac",
    "amax/init.lua",
    "amax/loader.lua",
    "amax/plugins/fps/fps.lua",
]

MANIFEST_NAME = "apblur_loader_manifest.json"


def install_loader(blur_dir: Path, zip_source: Path | None = None) -> None:
    if not (blur_dir / "Blur.exe").exists():
        raise SystemExit(f"Blur.exe not found in {blur_dir}")

    if zip_source and zip_source.exists():
        raw_bytes = zip_source.read_bytes()
    else:
        print(f"Downloading offline Lua loader base from {AMAX_CLIENT_ZIP_URL} ...")
        with urllib.request.urlopen(AMAX_CLIENT_ZIP_URL, timeout=30) as resp:
            raw_bytes = resp.read()

    installed: list[str] = []
    with zipfile.ZipFile(io.BytesIO(raw_bytes)) as zf:
        for rel_path in OFFLINE_LOADER_FILES:
            data = zf.read(rel_path)
            dst = blur_dir / Path(rel_path)
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_bytes(data)
            installed.append(rel_path)
            print(f"[OK] Installed {dst}")

    (blur_dir / "amax" / "log").mkdir(parents=True, exist_ok=True)
    manifest = blur_dir / MANIFEST_NAME
    manifest.write_text(json.dumps({"installed_files": installed}, indent=2), encoding="utf-8")
    print(f"[OK] Wrote rollback manifest to {manifest}")


def uninstall_loader(blur_dir: Path) -> None:
    manifest = blur_dir / MANIFEST_NAME
    files_to_remove = list(OFFLINE_LOADER_FILES)
    if manifest.exists():
        data = json.loads(manifest.read_text(encoding="utf-8"))
        files_to_remove = data.get("installed_files", files_to_remove)

    # Also remove deployed apBlur Lua files
    files_to_remove.extend(
        [
            "amax/plugins/plugins.lua",
            "amax/plugins/archipelago/init.lua",
            "amax/plugins/archipelago/hud_banner.lua",
            "amax/plugins/archipelago/catalog.lua",
            "amax/plugins/archipelago/blur_ap.dll",
        ]
    )

    for rel_path in files_to_remove:
        target = blur_dir / Path(rel_path)
        if target.exists():
            target.unlink()
            print(f"[REMOVED] {target}")

    if manifest.exists():
        manifest.unlink()

    # Clean empty amax directories bottom-up
    amax_root = blur_dir / "amax"
    if amax_root.exists():
        for sub in sorted(amax_root.rglob("*"), key=lambda p: len(p.parts), reverse=True):
            if sub.is_dir() and not any(sub.iterdir()):
                sub.rmdir()
        if not any(amax_root.iterdir()):
            amax_root.rmdir()

    print("[OK] Cleanly restored Blur directory to vanilla state.")


def main() -> None:
    parser = argparse.ArgumentParser(description="Manage offline Lua loader in Blur directory.")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--install", action="store_true", help="Install offline Lua loader")
    group.add_argument("--uninstall", action="store_true", help="Remove loader & mod files")
    parser.add_argument("--from-zip", type=Path, default=None, help="Optional cached amax_client_files.zip")
    args = parser.parse_args()

    blur_dir, _ = get_paths()
    if args.install:
        install_loader(blur_dir, args.from_zip)
    else:
        uninstall_loader(blur_dir)


if __name__ == "__main__":
    main()
