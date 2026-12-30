#!/usr/bin/env python3
"""Rebrand, isolate config, and strip overlapping settings sections from Argus v0.10.1 (AGPL-3.0)."""
from __future__ import annotations

import json
import sys
from pathlib import Path


def replace_exact(path: Path, old: str, new: str, label: str) -> None:
    text = path.read_text(encoding="utf-8")
    count = text.count(old)
    if count != 1:
        raise SystemExit(f"[patch_orbit_taskmgr] Expected 1 match for {label} in {path}, found {count}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def patch_manifest(root: Path) -> None:
    manifest_path = root / "resources" / "app.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    data["productName"] = "Orbit Task Manager"
    data["identifier"] = "dev.smoothorbit.taskmanager"
    data["publisher"] = "Smooth Orbit"
    data["copyright"] = "© 2026 Smooth Orbit (AGPL-3.0)"
    data["homepage"] = "https://github.com/NuLevka/Smooth-Orbit"
    data["community"] = {}
    manifest_path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def patch_settings_sections(root: Path) -> None:
    mod_rs = root / "src-gpui" / "src" / "frontend" / "pages" / "settings" / "mod.rs"
    old_sections = """pub(super) const SECTIONS: [&str; 10] = [
    "language",
    "startup",
    "hotkey",
    "privilege",
    "motion",
    "data",
    "ai",
    "rules",
    "update",
    "transfer",
];"""
    new_sections = """pub(super) const SECTIONS: [&str; 7] = [
    "language",
    "privilege",
    "motion",
    "data",
    "ai",
    "rules",
    "transfer",
];"""
    replace_exact(mod_rs, old_sections, new_sections, "SECTIONS")


def patch_settings_defaults(root: Path) -> None:
    settings_rs = root / "crates" / "argus-app" / "src" / "settings.rs"
    text = settings_rs.read_text(encoding="utf-8")
    marker = "impl Default for Settings {"
    idx = text.find(marker)
    if idx < 0:
        raise SystemExit(f"[patch_orbit_taskmgr] Missing {marker} in {settings_rs}")
    head, tail = text[:idx], text[idx:]
    replacements = [
        ("onboarding: 0,", "onboarding: 99,"),
        ('seen_version: String::new(),', 'seen_version: "0.10.1".into(),'),
        ("tray_visible: true,", "tray_visible: false,"),
        ("tray_card: true,", "tray_card: false,"),
        ("hotkey_enabled: true,", "hotkey_enabled: false,"),
        ("update_check: true,", "update_check: false,"),
        ("update_notify: true,", "update_notify: false,"),
        ("whats_new: true,", "whats_new: false,"),
    ]
    for old, new in replacements:
        if tail.count(old) != 1:
            raise SystemExit(f"[patch_orbit_taskmgr] Expected 1 match for {old} inside Default for Settings, found {tail.count(old)}")
        tail = tail.replace(old, new, 1)
    settings_rs.write_text(head + tail, encoding="utf-8")


def main() -> int:
    if len(sys.argv) != 2:
        raise SystemExit("Usage: patch_orbit_taskmgr.py <argus-src-root>")
    root = Path(sys.argv[1]).resolve()
    for rel in (
        "resources/app.json",
        "src-gpui/src/frontend/pages/settings/mod.rs",
        "crates/argus-app/src/settings.rs",
    ):
        if not (root / rel).is_file():
            raise SystemExit(f"[patch_orbit_taskmgr] Missing expected file: {rel}")

    patch_manifest(root)
    patch_settings_sections(root)
    patch_settings_defaults(root)
    print("[patch_orbit_taskmgr] Applied Orbit Task Manager patches successfully.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
