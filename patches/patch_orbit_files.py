#!/usr/bin/env python3
"""Strip overlapping shell/dock/updater features and apply Orbit defaults to RustyFiles v1.3.5 (MIT)."""
from __future__ import annotations

import sys
from pathlib import Path


def replace_exact(path: Path, old: str, new: str, label: str) -> None:
    text = path.read_text(encoding="utf-8")
    count = text.count(old)
    if count != 1:
        raise SystemExit(f"[patch_orbit_files] Expected 1 match for {label} in {path}, found {count}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def patch_settings_nav(root: Path) -> None:
    nav = root / "crates" / "rf-app" / "src" / "settings_nav.rs"
    replace_exact(
        nav,
        '(Cat::Windows, L::AppWindow, "rustyfiles ve Windows"),',
        '(Cat::Windows, L::AppWindow, "Windows"),',
        "CATS Windows label",
    )
    old_fn = """pub fn on_this_system(sub: Sub) -> bool {
    if crate::addons_page::id_of_page(sub).is_some() {
        return crate::addons_page::has_page(sub);
    }
    !(cfg!(target_os = "linux") && matches!(sub, Sub::DockGeneral | Sub::DockLook | Sub::DockLeft | Sub::DockMiddle | Sub::DockRight | Sub::DockAltTab | Sub::Desktop))
}"""
    new_fn = """pub fn on_this_system(sub: Sub) -> bool {
    if matches!(
        sub,
        Sub::DockGeneral
            | Sub::DockLook
            | Sub::DockLeft
            | Sub::DockMiddle
            | Sub::DockRight
            | Sub::DockAltTab
            | Sub::Desktop
            | Sub::HyperSearch
            | Sub::Addons
            | Sub::AddonHyperDownload
            | Sub::AddonHyperTask
            | Sub::AddonInalterm
            | Sub::AddonHypersnip
            | Sub::AddonHyperdrive
            | Sub::Ferry
            | Sub::Updates
            | Sub::GeneralStartup
            | Sub::About
    ) {
        return false;
    }
    if crate::addons_page::id_of_page(sub).is_some() {
        return crate::addons_page::has_page(sub);
    }
    true
}"""
    replace_exact(nav, old_fn, new_fn, "on_this_system")


def patch_settings_defaults(root: Path) -> None:
    lib = root / "crates" / "rf-settings" / "src" / "lib.rs"
    replacements = [
        ("auto_update: true,", "auto_update: false,"),
        ("show_whats_new: true,", "show_whats_new: false,"),
        ("preview_pdf_own: cfg!(target_os = \"linux\"),", "preview_pdf_own: true,"),
        ("hide_app_name_in_title: false,", "hide_app_name_in_title: true,"),
        ("quick_search: true,", "quick_search: false,"),
        ("hypersnip_snip: true,", "hypersnip_snip: false,"),
        ("donate_never: false,", "donate_never: true,"),
        ("tips_off: false,", "tips_off: true,"),
        ("star_asked: false,", "star_asked: true,"),
        ("quick_setup_closed: false,", "quick_setup_closed: true,"),
        ("hide_tray_icon: false,", "hide_tray_icon: true,"),
    ]
    for old, new in replacements:
        replace_exact(lib, old, new, f"default {old}")


def patch_window_title(root: Path) -> None:
    ws = root / "crates" / "rf-app" / "src" / "workspace.rs"
    replace_exact(
        ws,
        'if hide_app_name { label.to_string() } else { format!("{label} - rustyfiles") }',
        'if hide_app_name { label.to_string() } else { format!("{label} - Orbit Files") }',
        "window_title_for",
    )


def main() -> int:
    if len(sys.argv) != 2:
        raise SystemExit("Usage: patch_orbit_files.py <rustyfiles-src-root>")
    root = Path(sys.argv[1]).resolve()
    for rel in (
        "crates/rf-app/src/settings_nav.rs",
        "crates/rf-settings/src/lib.rs",
        "crates/rf-app/src/workspace.rs",
    ):
        if not (root / rel).is_file():
            raise SystemExit(f"[patch_orbit_files] Missing expected file: {rel}")

    patch_settings_nav(root)
    patch_settings_defaults(root)
    patch_window_title(root)
    print("[patch_orbit_files] Applied Orbit Files patches successfully.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
