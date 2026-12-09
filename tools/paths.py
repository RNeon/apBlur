"""Local path resolution for apBlur development scripts.

Developers can override default paths by creating a gitignored `local_paths.json`
at the repository root:
{
  "blur_dir": "D:/Juegos/Blur",
  "archipelago_dir": "D:/Archipielago/Archipelago"
}
"""
from __future__ import annotations

import json
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
LOCAL_CONFIG = REPO_ROOT / "local_paths.json"

DEFAULT_BLUR_DIR = Path(r"D:\Juegos\Blur")
DEFAULT_AP_DIR = Path(r"D:\Archipielago\Archipelago")


def get_paths() -> tuple[Path, Path]:
    blur_dir = DEFAULT_BLUR_DIR
    ap_dir = DEFAULT_AP_DIR
    if LOCAL_CONFIG.exists():
        cfg = json.loads(LOCAL_CONFIG.read_text(encoding="utf-8"))
        if "blur_dir" in cfg:
            blur_dir = Path(cfg["blur_dir"])
        if "archipelago_dir" in cfg:
            ap_dir = Path(cfg["archipelago_dir"])
    return blur_dir, ap_dir
