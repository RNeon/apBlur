#!/usr/bin/env python3
"""Extracts the matching release section from CHANGELOG.md for GitHub Releases."""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
CHANGELOG_PATH = REPO_ROOT / "CHANGELOG.md"
OUT_PATH = REPO_ROOT / "dist" / "release_notes.md"


def extract_section(changelog_text: str, tag: str) -> str:
    headings = list(re.finditer(r"^## \[([^\]]+)\].*$", changelog_text, flags=re.MULTILINE))
    if not headings:
        return ""

    norm_tag = tag.strip().lstrip("vV")
    base_semver = norm_tag.split("-")[0]
    base_stage = re.sub(r"\.\d+$", "", norm_tag)  # e.g. 0.2.2-alpha.1 -> 0.2.2-alpha

    chosen_idx = None
    for idx, match in enumerate(headings):
        h_ver = match.group(1).strip().lstrip("vV")
        if h_ver in (norm_tag, base_stage, base_semver):
            chosen_idx = idx
            break

    if chosen_idx is None:
        chosen_idx = 0

    start = headings[chosen_idx].end()
    end = headings[chosen_idx + 1].start() if (chosen_idx + 1) < len(headings) else len(changelog_text)
    body = changelog_text[start:end].strip()
    body = re.sub(r"\n---\s*$", "", body).strip()
    return body


def main() -> None:
    tag = sys.argv[1] if len(sys.argv) > 1 else ""
    if not CHANGELOG_PATH.is_file():
        return
    notes = extract_section(CHANGELOG_PATH.read_text(encoding="utf-8"), tag)
    if notes:
        OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
        OUT_PATH.write_text(notes + "\n", encoding="utf-8")
        print(f"[OK] Extracted release notes for '{tag or 'latest'}' -> {OUT_PATH} ({len(notes)} chars)")


if __name__ == "__main__":
    main()
