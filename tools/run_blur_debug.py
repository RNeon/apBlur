"""Launch Blur.exe with stdout/stderr piped to extracted/blur_lua_stdout.log.

Because `lua_hooks.asi` is compiled in release mode (`release_max_level_info`),
its `print_api()` and `print()` bindings write directly to process stdout via
`std::println!`. Launching Blur through this script captures all Lua logs in real time.
"""
from __future__ import annotations

import os
import re
import subprocess
from pathlib import Path

from paths import REPO_ROOT, get_paths

ANSI_RE = re.compile(r"\x1b\[[0-9;]*m")


def main() -> None:
    blur_dir, _ = get_paths()
    blur_exe = blur_dir / "Blur.exe"
    if not blur_exe.exists():
        raise SystemExit(f"Blur.exe not found at {blur_exe}")

    out_dir = REPO_ROOT / "extracted"
    out_dir.mkdir(parents=True, exist_ok=True)
    log_path = out_dir / "blur_lua_stdout.log"

    env = os.environ.copy()
    env["NO_COLOR"] = "1"

    print(f"Launching {blur_exe} ...")
    print(f"Capturing Lua output -> {log_path}")

    with log_path.open("w", encoding="utf-8", buffering=1) as log_fp:
        proc = subprocess.Popen(
            [str(blur_exe)],
            cwd=str(blur_dir),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            env=env,
            text=True,
            encoding="utf-8",
            errors="replace",
            bufsize=1,
        )
        assert proc.stdout is not None
        for line in proc.stdout:
            clean = ANSI_RE.sub("", line)
            log_fp.write(clean)
            if "[apBlur]" in clean or "amax/" in clean or "ERROR" in clean:
                print(clean, end="")
        rc = proc.wait()
        print(f"\nBlur.exe exited with code {rc}. Log saved to {log_path} ({log_path.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
