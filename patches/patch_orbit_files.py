#!/usr/bin/env python3
"""Deep Orbit Files integration patch for RustyFiles v1.3.5 (MIT).

- Keeps a clean, stripped Settings UI inside Orbit Files (appearance, tabs/dual panes, files/archives/tags,
  context menu, shortcuts/mouse, file search, preview pane, organizer, performance/backups) AND adds
  a button to jump to Smooth Orbit's unified settings (`../../smooth.exe --settings files`).
- Strips duplicate/dead shell, Dock, desktop replacement, DirectLook daemon, HyperSearch, HyperIsland,
  HyperMouse, HyperDrive, HyperDownload, Ferry, Shelf, Converter/Convert Ring, Add-ons, Updater,
  What's New, Startup, Seasonal, Donate, Star, Tips, and About pages & cards.
- Filters Overview tiles, feature chips, Recently Changed, Changed, and Search so stripped features
  never appear anywhere.
- Rebrands all user-visible strings, Win32 VERSIONINFO, tray tooltip, and localization values to
  Orbit Files (preserving FNV-1a translation keys and internal IPC/helper filenames).
- Adds self-detection fixes for running as `Files/current/OrbitFiles.exe`.
- Adds lightweight live hot-reload watcher for `Files/data/settings.toml` (400 ms poll, stable reads only).
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path


def replace_exact(path: Path, old: str, new: str, label: str) -> None:
    text = path.read_text(encoding="utf-8")
    count = text.count(old)
    if count != 1:
        raise SystemExit(f"[patch_orbit_files] Expected 1 match for {label} in {path}, found {count}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def replace_all(path: Path, old: str, new: str, label: str, min_count: int = 1) -> int:
    text = path.read_text(encoding="utf-8")
    count = text.count(old)
    if count < min_count:
        raise SystemExit(f"[patch_orbit_files] Expected >= {min_count} matches for {label} in {path}, found {count}")
    if count:
        path.write_text(text.replace(old, new), encoding="utf-8")
    return count


BRAND_SKIP_RE = re.compile(
    r"(rustyfiles_dialog\.dll|rustyfiles-elevated\.exe|rustyfiles-shellguard\.exe|"
    r"rustyfiles-launcher\.exe|rustyfiles-exe\.txt|rustyfiles\.toml|"
    r"directlook\.exe|rustyfiles:settings|rustyfiles:downloads|rustyfiles-shell:|RUSTYFILES_[A-Z0-9_]+|"
    r"https?://[^\s\"')]*rustyfiles[^\s\"')]*|gelenmedya/rustyfiles)",
    re.IGNORECASE,
)


def rebrand_text(s: str) -> str:
    """Replace user-visible RustyFiles / Gelen Medya / HyperGlass mentions with Orbit Files terms."""
    low = s.lower()
    if (
        "rustyfiles" not in low
        and "gelen medya" not in low
        and "hyperglass" not in low
        and "directlook" not in low
        and "hyper" not in low
        and "ferry" not in low
        and "inalterm" not in low
    ):
        return s
    placeholders: list[str] = []

    def stash(m: re.Match[str]) -> str:
        placeholders.append(m.group(0))
        return f"\x00P{len(placeholders) - 1}\x00"

    protected = BRAND_SKIP_RE.sub(stash, s)
    protected = re.sub(r"\brustyfiles\.exe\b", "OrbitFiles.exe", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\brustyfiles\.lnk\b", "Orbit Files.lnk", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\brustyfiles\.log\b", "orbit-files.log", protected, flags=re.IGNORECASE)
    protected = re.sub(r"rustyfiles", "Orbit Files", protected, flags=re.IGNORECASE)
    protected = re.sub(r"Gelen Medya", "Smooth Orbit", protected, flags=re.IGNORECASE)
    protected = re.sub(r"HyperGlass", "Glass", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bDirectLook\b", "Preview", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bdirectlook\.toml\b", "preview.toml", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bHyperSearch\b", "Orbit Search", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bHyperMouse\b", "Pointer effects", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bHyperIsland\b", "Orbit Island", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bHyperTask\b", "Orbit Task Manager", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bhyperdownload\b", "Downloader", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bhyperdrive\b", "Cloud drives", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bhypersnip\b", "Screen capture", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\binalterm\b", "Terminal", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\bFerry\b", "File transfer", protected, flags=re.IGNORECASE)
    for i, orig in enumerate(placeholders):
        protected = protected.replace(f"\x00P{i}\x00", orig)
    return protected


def patch_json_values(obj):
    if isinstance(obj, str):
        return rebrand_text(obj)
    if isinstance(obj, list):
        return [patch_json_values(x) for x in obj]
    if isinstance(obj, dict):
        return {k: patch_json_values(v) for k, v in obj.items()}
    return obj


STRIPPED_KEY_CHECK = """
fn is_stripped_key(k: &str) -> bool {
    let k = k.to_ascii_lowercase();
    k.starts_with("dock_")
        || k.starts_with("shell_")
        || k.starts_with("desktop_")
        || k.starts_with("directlook_")
        || k.starts_with("ferry_")
        || k.starts_with("hyper")
        || k.starts_with("addon")
        || k.starts_with("season")
        || matches!(
            k.as_str(),
            "quick_search"
                | "cursor_blur"
                | "beta_updates"
                | "auto_update"
                | "show_whats_new"
                | "donate_never"
                | "tips_off"
                | "star_asked"
                | "quick_setup_closed"
                | "hide_tray_icon"
                | "run_in_background"
                | "convert"
                | "convert_ring"
                | "shelf"
        )
}
"""


def patch_settings_nav(root: Path) -> None:
    nav = root / "crates" / "rf-app" / "src" / "settings_nav.rs"
    replace_exact(
        nav,
        '(Cat::Windows, L::AppWindow, "rustyfiles ve Windows"),',
        '(Cat::Windows, L::AppWindow, "Windows"),',
        "CATS Windows label",
    )
    replace_exact(
        nav,
        '"rustyfiles\'taki kısayollar"',
        '"Orbit Files\'taki kısayollar"',
        "Shortcuts subtitle",
    )
    replace_exact(
        nav,
        's(Sub::Organizer, Cat::Addons, L::WandSparkles, "Dosya düzenleyici",',
        's(Sub::Organizer, Cat::Files, L::WandSparkles, "Dosya düzenleyici",',
        "move Organizer under Files to hide empty Addons category",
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
            | Sub::HyperMouse
            | Sub::HyperSearch
            | Sub::LookWindow
            | Sub::LookContent
            | Sub::Addons
            | Sub::AddonHyperDownload
            | Sub::AddonHyperTask
            | Sub::AddonInalterm
            | Sub::AddonHypersnip
            | Sub::AddonHyperdrive
            | Sub::Ferry
            | Sub::Updates
            | Sub::GeneralStartup
            | Sub::GeneralSeasonal
            | Sub::WindowsStartup
            | Sub::About
    ) {
        return false;
    }
    if crate::addons_page::id_of_page(sub).is_some() {
        return false;
    }
    true
}"""
    replace_exact(nav, old_fn, new_fn, "on_this_system")


def patch_settings_overview_and_changed(root: Path) -> None:
    ov = root / "crates" / "rf-app" / "src" / "settings_overview.rs"
    old_most = """pub(crate) const MOST_ASKED: [Tile; 12] = [
    tile("preset:run_mode", Some("rustyfiles nasıl çalışsın"), Some(Sub::WindowsExplorer)),
    tile("preset:glass", Some("Cam"), Some(Sub::AppearanceGlass)),
    tile("dock_magnify", None, None),
    tile("beta_updates", Some("Güncelleme kanalı"), None),
    tile("shell_taskbar_fully_hidden", None, None),
    tile("dock_hyperisland", None, None),
    // (the switcher's own switch since M28, the Alt+Tab page's hero)
    tile("shell_own_switcher", None, None),
    tile("desktop_live_wallpaper", None, None),
    tile("menu_show_all", Some("Tüm komutları göster"), None),
    tile("dock_tray_all_icons", None, None),
    tile("dock_apps_left", None, None),
    tile("launch_in_new_window", Some("Başka programlardan açılan klasörler şurada açılsın"), None),
];"""
    new_most = """pub(crate) const MOST_ASKED: [Tile; 6] = [
    tile("show_hidden", Some("Gizli öğeleri göster"), Some(Sub::FilesView)),
    tile("show_extensions", Some("Dosya uzantılarını göster"), Some(Sub::FilesView)),
    tile("preview_open", Some("Önizleme paneli"), Some(Sub::FilesPreview)),
    tile("browse_archives", Some("Arşivleri klasör gibi aç"), Some(Sub::FilesArchives)),
    tile("menu_show_all", Some("Tüm komutları göster"), None),
    tile("launch_in_new_window", Some("Başka programlardan açılan klasörler şurada açılsın"), None),
];"""
    replace_exact(ov, old_most, new_most, "MOST_ASKED")

    old_feat = """pub(crate) const FEATURES: [(&str, &str, L); 8] = [
    ("dock_enabled", "Dock", L::PanelBottom),
    ("shell_desktop_cover", "Masaüstü", L::Monitor),
    ("directlook_enabled", "DirectLook", L::Eye),
    ("quick_search", "HyperSearch", L::Search),
    ("dock_hyperisland", "HyperIsland", L::Sparkles),
    ("cursor_blur", "HyperMouse", L::MousePointer),
    ("ferry_enabled", "Ferry", L::Send),
    ("org:auto_enabled", "Dosya düzenleyici", L::WandSparkles),
];"""
    new_feat = """pub(crate) const FEATURES: [(&str, &str, L); 3] = [
    ("preview_open", "Önizleme paneli", L::Eye),
    ("browse_archives", "Arşivler", L::FileArchive),
    ("org:auto_enabled", "Dosya düzenleyici", L::WandSparkles),
];"""
    replace_exact(ov, old_feat, new_feat, "FEATURES")

    old_val = """    match id {
        "preset:run_mode" => (run_mode_words_now(s, cx).unwrap_or_default().to_string(), None),
        "preset:glass" => (glass_preset_name(crate::glass_preset::of(s)).to_string(), Some(glass_preset_select(p, s))),
        "beta_updates" => (update_channels().into_iter().find(|(c, _)| *c == s.beta_updates).map(|(_, l)| l).unwrap_or_default(), Some(update_channel_control(p, s))),
        "menu_show_all" => (on_off(s.menu_show_all).to_string(), Some(sw("menu-all", p, s.menu_show_all, |s, v| s.menu_show_all = v))),
        "launch_in_new_window" => (launch_window_choices().into_iter().find(|(c, _)| *c == s.launch_in_new_window).map(|(_, l)| l).unwrap_or_default(), Some(launch_window_control(p, s))),
        "desktop_live_wallpaper" => match crate::desktop_page::switch_of(s, id) {
            Some((on, set)) => (on_off(on).to_string(), Some(crate::settings_view::switch("desktop-live-wallpaper", p, on, move |_, cx| settings::update(cx, |s| set(s, !on))))),
            None => (String::new(), None),
        },
        _ => match crate::dock_page::mirror(p, s, id) {
            Some((control, value)) => (value.unwrap_or_default(), Some(control)),
            None => (String::new(), None),
        },
    }"""
    new_val = """    let _ = (cx, glass_preset_name, glass_preset_select, run_mode_words_now, update_channel_control, update_channels);
    match id {
        "show_hidden" => (on_off(s.show_hidden).to_string(), Some(sw("ov-hidden", p, s.show_hidden, |s, v| s.show_hidden = v))),
        "show_extensions" => (on_off(s.show_extensions).to_string(), Some(sw("ov-ext", p, s.show_extensions, |s, v| s.show_extensions = v))),
        "preview_open" => (on_off(s.preview_open).to_string(), Some(sw("ov-preview", p, s.preview_open, |s, v| s.preview_open = v))),
        "browse_archives" => (on_off(s.browse_archives).to_string(), Some(sw("ov-archives", p, s.browse_archives, |s, v| s.browse_archives = v))),
        "menu_show_all" => (on_off(s.menu_show_all).to_string(), Some(sw("menu-all", p, s.menu_show_all, |s, v| s.menu_show_all = v))),
        "launch_in_new_window" => (launch_window_choices().into_iter().find(|(c, _)| *c == s.launch_in_new_window).map(|(_, l)| l).unwrap_or_default(), Some(launch_window_control(p, s))),
        _ => (String::new(), None),
    }"""
    replace_exact(ov, old_val, new_val, "value_and_control")

    old_fs = """fn feature_state(id: &str, s: &Settings, cx: &mut App) -> (bool, bool) {
    match id {
        "shell_desktop_cover" => crate::desktop_page::switch_of(s, id).map_or((false, false), |(on, _)| (on, true)),
        "directlook_enabled" => (s.directlook_enabled, true),
        "quick_search" => (s.quick_search, true),
        "cursor_blur" => (s.cursor_blur, true),
        "ferry_enabled" => (s.ferry_enabled, true),
        "org:auto_enabled" => (crate::organizer::state(cx).file.auto_enabled, true),
        _ => crate::dock_page::switch_of(s, id).map_or((false, false), |(on, live, _)| (on, live)),
    }
}"""
    new_fs = """fn feature_state(id: &str, s: &Settings, cx: &mut App) -> (bool, bool) {
    match id {
        "preview_open" => (s.preview_open, true),
        "browse_archives" => (s.browse_archives, true),
        "org:auto_enabled" => (crate::organizer::state(cx).file.auto_enabled, true),
        _ => (false, false),
    }
}"""
    replace_exact(ov, old_fs, new_fs, "feature_state")

    old_sf = """fn set_feature(id: &'static str, on: bool, window: &mut Window, cx: &mut App) {
    match id {
        "shell_desktop_cover" => {
            if let Some((_, set)) = crate::desktop_page::switch_of(cx.global::<Settings>(), id) {
                settings::update(cx, |s| set(s, on));
            }
        }
        "directlook_enabled" => crate::settings_view::set_directlook(on, window, cx),
        "quick_search" => settings::update(cx, |s| s.quick_search = on),
        "cursor_blur" => settings::update(cx, |s| s.cursor_blur = on),
        "ferry_enabled" => settings::update(cx, |s| s.ferry_enabled = on),
        "org:auto_enabled" => crate::organizer::update(cx, |f| f.auto_enabled = on),
        _ => {
            if let Some((_, _, set)) = crate::dock_page::switch_of(cx.global::<Settings>(), id) {
                settings::update(cx, |s| set(s, on));
            }
        }
    }
    window.refresh();
}"""
    new_sf = """fn set_feature(id: &'static str, on: bool, window: &mut Window, cx: &mut App) {
    match id {
        "preview_open" => settings::update(cx, |s| s.preview_open = on),
        "browse_archives" => settings::update(cx, |s| s.browse_archives = on),
        "org:auto_enabled" => crate::organizer::update(cx, |f| f.auto_enabled = on),
        _ => {}
    }
    window.refresh();
}"""
    replace_exact(ov, old_sf, new_sf, "set_feature")

    # Add Smooth Orbit settings jump card at bottom of Overview & filter recent changes.
    old_recent_filter = """    let shown: Vec<(usize, Sub, String, Option<String>, String, i64)> = s
        .settings_recent
        .iter()
        .zip(rows)
        .enumerate()
        .filter_map(|(i, ((_, old, at), row))| {
            let (sub, title, words) = row?;
            Some((i, sub, title?, words, old.clone(), *at))
        })
        .take(RECENT_SHOWN)
        .collect();"""
    new_recent_filter = """    let shown: Vec<(usize, Sub, String, Option<String>, String, i64)> = s
        .settings_recent
        .iter()
        .zip(rows)
        .enumerate()
        .filter_map(|(i, ((field, old, at), row))| {
            if is_stripped_key(field) {
                return None;
            }
            let (sub, title, words) = row?;
            if !crate::settings_nav::on_this_system(sub) {
                return None;
            }
            Some((i, sub, title?, words, old.clone(), *at))
        })
        .take(RECENT_SHOWN)
        .collect();"""
    replace_exact(ov, old_recent_filter, new_recent_filter, "recent filter")

    old_rec_call = "    let mut changed: Vec<(String, Vec<String>)> =\n        after.keys().chain(before.keys()).filter(|k| before.get(*k) != after.get(*k)).map(|k| record_of(k)).filter(|(key, _)| keep(key)).collect();"
    new_rec_call = "    let mut changed: Vec<(String, Vec<String>)> =\n        after.keys().chain(before.keys()).filter(|k| before.get(*k) != after.get(*k)).map(|k| record_of(k)).filter(|(key, _)| !is_stripped_key(key) && keep(key)).collect();"
    replace_exact(ov, old_rec_call, new_rec_call, "recorded stripped filter")

    old_changed_count = "    let changed = drawn(s, |d| d.differ) + crate::settings_changed::look_changed(&crate::look::config::get(cx).clone()).len();"
    new_changed_count = "    let changed = crate::settings_changed::changed_all_now(s, &crate::look::config::get(cx).clone()).len();"
    replace_exact(ov, old_changed_count, new_changed_count, "overview changed count")

    # Add Smooth Orbit link button right before `out` return in `page()`
    old_ov_ret = """    // New in this version (left out while the table is empty)
    if !NEW_IN.is_empty() {"""
    new_ov_ret = """    // Quick link to Smooth Orbit unified settings
    {
        let open_orbit = button(("ov-orbit", 0usize), p, "Smooth Orbit", |_, _| {
            crate::workspace::open_orbit_settings();
        });
        let label = if crate::i18n::active().code() == "ru-RU" {
            "Настройки Smooth Orbit"
        } else {
            "Smooth Orbit settings"
        };
        let hint = if crate::i18n::active().code() == "ru-RU" {
            "Тема, акцент, автозапуск, Win+E и общие параметры панели"
        } else {
            "Theme, accent, startup, Win+E and shared bar options"
        };
        out.push(heading(p, "Smooth Orbit"));
        out.push(row(p, label.to_string(), hint.to_string(), vec![open_orbit]));
    }
    // New in this version (left out while the table is empty)
    if !NEW_IN.is_empty() {"""
    replace_exact(ov, old_ov_ret, new_ov_ret, "overview Smooth Orbit button")

    # Append helper function to settings_overview.rs
    ov.write_text(ov.read_text(encoding="utf-8") + "\n" + STRIPPED_KEY_CHECK, encoding="utf-8")

    # Filter settings_changed.rs so stripped pages never show up in Changed view or page chips.
    sc = root / "crates" / "rf-app" / "src" / "settings_changed.rs"
    old_all = """pub(crate) fn changed_all_now(s: &Settings, look: &LookSettings) -> Vec<Changed> {
    let mut out = changed_now(s);
    out.extend(look_changed(look));
    let order = |sub: Sub| crate::settings_nav::SUBS.iter().position(|i| i.sub == sub).unwrap_or(usize::MAX);
    out.sort_by_key(|c| order(c.sub));
    out
}"""
    new_all = """pub(crate) fn changed_all_now(s: &Settings, look: &LookSettings) -> Vec<Changed> {
    let mut out = changed_now(s);
    out.extend(look_changed(look));
    out.retain(|c| crate::settings_nav::on_this_system(c.sub));
    let order = |sub: Sub| crate::settings_nav::SUBS.iter().position(|i| i.sub == sub).unwrap_or(usize::MAX);
    out.sort_by_key(|c| order(c.sub));
    out
}"""
    replace_exact(sc, old_all, new_all, "changed_all_now filter")

    old_look_c = """pub(crate) fn look_changed(look: &LookSettings) -> Vec<Changed> {
    [Sub::LookWindow, Sub::LookContent]
        .into_iter()
        .flat_map(|sub| crate::settings_reset::look_changed_on(look, sub).into_iter().map(move |f| Changed { sub, title: None, fields: vec![f], now: None, default: None, action: None }))
        .collect()
}"""
    new_look_c = """pub(crate) fn look_changed(_look: &LookSettings) -> Vec<Changed> {
    Vec::new()
}"""
    replace_exact(sc, old_look_c, new_look_c, "look_changed returns empty (DirectLook stripped)")


def patch_settings_view_clutter(root: Path) -> None:
    sv = root / "crates" / "rf-app" / "src" / "settings_view.rs"
    # Remove run_mode_card ("Как работает rustyfiles" / Dock / Shell selector) from WindowsExplorer.
    replace_exact(
        sv,
        "    out.extend(vec![run_mode_card(p, s), open_folders, catch_explorer]);",
        "    out.extend(vec![open_folders, catch_explorer]);",
        "WindowsExplorer remove run_mode_card",
    )
    # Remove Dock mentions from Glass preset UI.
    replace_exact(
        sv,
        '                Preset::Everywhere => t!("Pencere, menüler, Dock, Alt+Tab ve Aç / Kaydet penceresi"),',
        '                Preset::Everywhere => t!("Pencere, menüler ve Aç / Kaydet penceresi"),',
        "glass preset everywhere desc",
    )
    replace_exact(
        sv,
        '                Preset::DockOnly => t!("Pencere Mica kalır; Dock ve Alt+Tab cam"),',
        '                Preset::DockOnly => t!("Standart"),',
        "glass preset dock-only desc",
    )
    replace_exact(
        sv,
        '                Preset::None => t!("Pencere ve Dock düz ya da Mica; kayıt ve ekran paylaşımı için"),',
        '                Preset::None => t!("Kayıt ve ekran paylaşımı için düz ya da Mica"),',
        "glass preset none desc",
    )
    replace_exact(
        sv,
        '        Some(Preset::DockOnly) => t!("Yalnızca Dock\'ta cam"),',
        '        Some(Preset::DockOnly) => t!("Standart"),',
        "glass preset name dock-only",
    )
    replace_exact(
        sv,
        '    let unused = (!(window || crate::dock_page::draws_glass(s))).then_some(t!("Şu an HyperGlass\'ı kullanan bir şey yok: pencerenin arka planı HyperGlass değil, Dock da kapalı ya da düz."));',
        '    let unused = (!window).then_some(t!("Pencerenin arka planı düz ya da Mica."));',
        "glass tuning unused note",
    )
    # Remove ferry and shelf toolbar customization buttons.
    replace_exact(
        sv,
        "const BUTTONS: [(&str, &str, &str, bool); 40] = [",
        "const BUTTONS: [(&str, &str, &str, bool); 38] = [",
        "toolbar BUTTONS len 40 -> 38",
    )
    replace_exact(
        sv,
        '                ("ferry", "tb-ferry", "Ferry ile gönder", true),\n',
        "",
        "toolbar remove ferry button",
    )
    replace_exact(
        sv,
        '                ("shelf", "tb-shelf", "Raf", true),\n',
        "",
        "toolbar remove shelf button",
    )
    # Disable Ferry page_seen hook inside settings_view.
    replace_exact(
        sv,
        """    if page_shown && page == Some(Page::Ferry) {
        crate::ferry::page_seen(window.window_handle(), cx);
    }""",
        "    let _ = page;",
        "disable ferry::page_seen",
    )


def patch_settings_defaults(root: Path) -> None:
    lib = root / "crates" / "rf-settings" / "src" / "lib.rs"
    replacements = [
        ("auto_update: true,", "auto_update: false,"),
        ("show_whats_new: true,", "show_whats_new: false,"),
        ('preview_pdf_own: cfg!(target_os = "linux"),', "preview_pdf_own: true,"),
        ("hide_app_name_in_title: false,", "hide_app_name_in_title: true,"),
        ("quick_search: true,", "quick_search: false,"),
        ("directlook_enabled: true,", "directlook_enabled: true,"),
        ("hypersnip_snip: true,", "hypersnip_snip: false,"),
        ("donate_never: false,", "donate_never: true,"),
        ("tips_off: false,", "tips_off: true,"),
        ("star_asked: false,", "star_asked: true,"),
        ("quick_setup_closed: false,", "quick_setup_closed: true,"),
        ("hide_tray_icon: false,", "hide_tray_icon: true,"),
        ("            convert: true,", "            convert: false,"),
        ("            convert_ring: true,", "            convert_ring: false,"),
        ("            shelf: true,", "            shelf: false,"),
        # Curated high-value defaults for Orbit Files.
        ("folder_animations: FolderAnimPref::Off,", "folder_animations: FolderAnimPref::Auto,"),
        ("inactive_tab_style: InactiveTabStyle::Off,", "inactive_tab_style: InactiveTabStyle::Dividers,"),
        ("tab_wheel_switch: false,", "tab_wheel_switch: true,"),
        ("new_tabs_beside: false,", "new_tabs_beside: true,"),
        ("focus_new_tab: false,", "focus_new_tab: true,"),
        ("backspace_to_parent: false,", "backspace_to_parent: true,"),
        ("menu_show_all: false,", "menu_show_all: true,"),
        ("sidebar_drive_space: false,", "sidebar_drive_space: true,"),
        ("sidebar_drive_free: false,", "sidebar_drive_free: true,"),
        ("sidebar_groups_on: false,", "sidebar_groups_on: true,"),
        ("bookmarks_bar: false,", "bookmarks_bar: true,"),
        ("preview_folder_contents: false,", "preview_folder_contents: true,"),
        ("preview_compare: false,", "preview_compare: true,"),
        ("preview_folder_size_on_request: false,", "preview_folder_size_on_request: true,"),
        ("folder_size_on_hover: false,", "folder_size_on_hover: true,"),
        ("folder_sizes_button: false,", "folder_sizes_button: true,"),
        ("folder_sizes_everything: false,", "folder_sizes_everything: true,"),
        ("type_to_filter: false,", "type_to_filter: true,"),
        ("filter_arrow_navigation: false,", "filter_arrow_navigation: true,"),
        ("search_as_you_type: false,", "search_as_you_type: true,"),
        ("file_type_colors: false,", "file_type_colors: true,"),
        ("heatmap: false,", "heatmap: true,"),
        ("heatmap_style: HeatStyle::Row,", "heatmap_style: HeatStyle::Column,"),
        ("sound_waves: false,", "sound_waves: true,"),
        ("sound_hover_play: false,", "sound_hover_play: true,"),
        ("statusbar_media_duration: false,", "statusbar_media_duration: true,"),
        ("spring_folders: false,", "spring_folders: true,"),
        ("scroll_past_end: false,", "scroll_past_end: true,"),
        ("copy_verify: CopyVerify::Off,", "copy_verify: CopyVerify::Quick,"),
    ]
    for old, new in replacements:
        replace_exact(lib, old, new, f"default {old.strip()}")


def patch_workspace(root: Path) -> None:
    ws = root / "crates" / "rf-app" / "src" / "workspace.rs"

    # Keep built-in (cleaned) Settings tab openable inside Orbit Files, AND expose open_orbit_settings() helper.
    replace_exact(
        ws,
        "pub fn show_settings(cx: &mut App) -> bool {",
        """/// Opens Smooth Orbit's unified Settings directly on the File manager page (`../../smooth.exe --settings files`).
pub fn open_orbit_settings() -> bool {
    let smooth = std::env::current_exe().ok().and_then(|exe| {
        let dir = exe.parent()?;
        let files = if dir.file_name()?.eq_ignore_ascii_case("current") { dir.parent()? } else { dir };
        files.parent().map(|root| root.join("smooth.exe"))
    });
    if let Some(exe) = smooth.filter(|p| p.is_file()) {
        #[cfg(windows)]
        rf_win::look::win::allow_any_foreground();
        match std::process::Command::new(exe).args(["--settings", "files"]).spawn() {
            Ok(_) => return true,
            Err(error) => log::warn!("Orbit Files: {error}"),
        }
    }
    #[cfg(windows)]
    {
        let msg = if crate::i18n::active().code() == "ru-RU" {
            "Не удалось открыть настройки. Восстанови установку Smooth Orbit."
        } else {
            "Could not open settings. Please repair your Smooth Orbit installation."
        };
        rf_win::single_instance::notice("Orbit Files", msg);
    }
    false
}

pub fn show_settings(cx: &mut App) -> bool {""",
        "add open_orbit_settings helper",
    )

    # Strip command bar ferry/shelf, sidebar HyperDownload, statusbar update pills, star/donate/tip strips, ToggleShelf.
    replace_exact(
        ws,
        '                "ferry" => extra("ferry").then(|| drop("cb-ferry", L::Send, None, "Ferry ile gönder", ferry_sel, look("ferry"), cx, |_, _| crate::ctx_menu::BarMenu::Ferry).into_any_element()),',
        '                "ferry" => None,',
        "toolbar ferry",
    )
    replace_exact(
        ws,
        """                "shelf" => extra("shelf").then(|| {
                    toggle("cb-shelf", L::Inbox, t!("Raf"), "", shelf_on, true, look("shelf"), cx, |_, w, cx| w.dispatch_action(Box::new(ToggleShelf), cx))
                        .flex_shrink_0().into_any_element()
                }),""",
        '                "shelf" => None,',
        "toolbar shelf",
    )
    replace_all(ws, "crate::addons::installed(crate::hyperdownload::ID).is_some()", "false", "sidebar HyperDownload", 2)
    replace_exact(ws.with_name("actions.rs"), '        KeyBinding::new("ctrl-shift-s", AddToShelf, f),\n', "", "remove unused shortcut")
    replace_exact(
        root / "crates/rf-core/src/history.rs",
        '"rustyfiles:downloads" => Some(Location::Downloads),',
        '"rustyfiles:downloads" => Some(Location::Home),',
        "legacy HyperDownload tab",
    )
    replace_exact(
        root / "crates/rf-core/src/history.rs",
        '"rustyfiles:settings" => Some(Location::Settings),',
        '"rustyfiles:settings" => Some(Location::Home),',
        "legacy session settings tab",
    )
    replace_exact(
        ws,
        "                update: matches!(crate::installer::state(), crate::installer::State::Ready(_)) || crate::addons_page::update_waiting().is_some(),",
        "                update: false,",
        "statusbar held update flag",
    )
    replace_exact(
        ws,
        "                    .children(matches!(crate::installer::state(), crate::installer::State::Ready(_)).then(|| {",
        "                    .children((false && matches!(crate::installer::state(), crate::installer::State::Ready(_))).then(|| {",
        "statusbar update-ready pill",
    )
    replace_exact(
        ws,
        "                    .children(crate::addons_page::update_waiting().map(|what| {",
        "                    .children(None::<&'static str>.map(|what| {",
        "statusbar addon-update pill",
    )
    replace_exact(
        ws,
        "        let star_strip = (self.picker.is_none() && crate::installer::star_due(cx.global::<crate::settings::Settings>())).then(|| {",
        "        let star_strip = (false && self.picker.is_none() && crate::installer::star_due(cx.global::<crate::settings::Settings>())).then(|| {",
        "star_strip",
    )
    replace_exact(
        ws,
        """            not_watched.or_else(|| crate::notices::strip(&p, cx)).or_else(|| {
                let busy = self.ops.read(cx).running() > 0;
                crate::suggest::strip(&p, busy, cx)
            })""",
        "            not_watched",
        "tip_strip",
    )
    replace_exact(
        ws,
        "        let donate_strip = (self.picker.is_none() && crate::installer::donate_due(cx.global::<crate::settings::Settings>())).then(|| {",
        "        let donate_strip = (false && self.picker.is_none() && crate::installer::donate_due(cx.global::<crate::settings::Settings>())).then(|| {",
        "donate_strip",
    )
    replace_exact(
        ws,
        "            .on_action(cx.listener(|this, _: &ToggleShelf, _, cx| this.toggle_shelf(cx)))",
        "            .on_action(cx.listener(|_, _: &ToggleShelf, _, _| {}))",
        "ToggleShelf action",
    )
    replace_all(ws, '"Downloads - rustyfiles"', '"Downloads - Orbit Files"', "title tests")
    replace_all(ws, '"test1 - rustyfiles"', '"test1 - Orbit Files"', "named title tests")
    replace_exact(
        ws,
        'if hide_app_name { label.to_string() } else { format!("{label} - rustyfiles") }',
        'if hide_app_name { label.to_string() } else { format!("{label} - Orbit Files") }',
        "window_title_for",
    )


def patch_lib_rs(root: Path) -> None:
    lib = root / "crates" / "rf-app" / "src" / "lib.rs"
    replace_exact(lib, "    shell::keylayer::watch_main(cx);", "    // Win+E belongs to Smooth Orbit.", "one Win+E owner")
    replace_exact(
        lib,
        '    let registers = pick.is_none() && !dock && !switcher_preview && std::env::var_os("RUSTYFILES_CONFIG_DIR").is_none() && !portable_beside_installed;',
        '    let registers = false; // Never adopt another installation\'s folder or dialog registrations.',
        "no startup registry repair",
    )
    replace_exact(lib, '                    "rustyfiles",', '                    "Orbit Files",', "elevated instance title")
    installer = lib.with_name("installer.rs")
    replace_exact(installer, '"velopack.rustyfiles"', '"SmoothOrbit.Files"', "application ID")
    replace_exact(installer, '"velopack.rustyfiles.portable"', '"SmoothOrbit.Files"', "portable application ID")
    replace_exact(lib.with_name("toolbar_layout.rs"), '&s(&["dual", "shelf"])[..]', '&s(&["dual"])[..]', "removed shelf test")
    replace_exact(lib, "    installer::startup();", "    // Orbit owns installation and updates.", "Velopack")
    replace_exact(lib, "    dock::control::start_if_wanted(&s);", "    // Orbit owns dock: let _ = &s;", "dock::control::start_if_wanted")
    replace_exact(lib, "    ferry::init(cx);", "    // Orbit owns file transfer", "ferry::init")
    replace_exact(lib, "        hyperdrive::apply(cx.global::<settings::Settings>().hyperdrive_enabled, cx);", "        // Orbit disabled hyperdrive", "hyperdrive::apply")
    replace_exact(lib, "        installer::count_window_from_none(cx);", "        // Orbit disabled start nag counter", "count_window_from_none")
    replace_exact(lib, "            whats_new::offer(cx);", "            // Orbit disabled What's New tab", "whats_new::offer")
    replace_exact(
        lib,
        "        settings::prewarm_icon_pack(cx);",
        """        settings::prewarm_icon_pack(cx);
        if !dock {
            settings::watch_external_settings(cx);
        }""",
        "start watch_external_settings",
    )
    replace_exact(lib, "                installer::count_start(cx);", "                // Orbit disabled start counter", "count_start")
    replace_exact(lib, "                donate::refresh();", "                // Orbit disabled donate fetch", "donate::refresh")
    replace_exact(lib, "                        installer::ask_first_start(cx);", "                        // Orbit owns default file manager prompt", "ask_first_start")
    replace_exact(lib, "        installer::set_update_channel(cx.global::<settings::Settings>().beta_updates);", "        // Orbit owns updates", "set_update_channel")
    replace_exact(lib, "        installer::spawn_checks(cx, |cx| cx.refresh_windows());", "        // Orbit owns updates", "spawn_checks")
    replace_exact(
        lib,
        """        if !bar_preview {
            addons_page::start_checks(cx);
        }""",
        "        let _ = bar_preview; // Orbit owns module management",
        "addons_page::start_checks",
    )
    replace_exact(
        lib,
        '        if std::env::var_os("RUSTYFILES_MULTI_INSTANCE").is_none() && !bar_preview {',
        '        if false && std::env::var_os("RUSTYFILES_MULTI_INSTANCE").is_none() && !bar_preview {',
        "hd-host thread",
    )
    replace_exact(lib, "        quick_search::init(cx);", "        // Orbit owns global search", "quick_search::init")
    replace_exact(
        root / "crates/rf-app/src/look/config.rs",
        "            look_tray_icon: true,",
        "            look_tray_icon: false,",
        "disable duplicate look tray icon",
    )
    replace_exact(
        root / "crates/rf-app/src/look/app.rs",
        """        cx.on_window_closed(|cx, _| {
            if !LookManager::is_visible(cx) {
                let stays = cx.global::<LookSettings>().stays_alone();
                std::thread::spawn(move || {
                    let told = rf_win::single_instance::send_to(&rf_win::single_instance::instance_name(), &ToApp::LookClosed.encode());
                    // rustyfiles is gone and nothing else needs DirectLook (issue 440): it leaves too
                    if !told && !stays && let Some(tx) = AGAIN.get() {
                        let _ = tx.unbounded_send(Msg::Quit);
                    }
                });
                // with no preview open for a while, the memory the last one used goes back to Windows (issue 440: ~200 MB idle)
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(std::time::Duration::from_secs(20)).await;
                    if !cx.update(LookManager::is_visible) {
                        rf_win::memory::trim_working_set();
                    }
                })
                .detach();
            }
        })""",
        """        cx.on_window_closed(|cx, _| {
            if !LookManager::is_visible(cx) {
                let stays = cx.global::<LookSettings>().stays_alone();
                std::thread::spawn(move || {
                    let _ = rf_win::single_instance::send_to(&rf_win::single_instance::instance_name(), &ToApp::LookClosed.encode());
                });
                // On-demand preview: defer exit briefly so a rapid Space->Space reopen reuses this process;
                // generation guard prevents an earlier close timer from quitting after a newer preview cycle.
                if !stays {
                    static CLOSE_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                    let close_gen = CLOSE_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                    cx.spawn(async move |cx| {
                        cx.background_executor().timer(std::time::Duration::from_secs(4)).await;
                        if CLOSE_GEN.load(std::sync::atomic::Ordering::SeqCst) == close_gen && !cx.update(LookManager::is_visible) {
                            let _ = cx.update(|cx| {
                                if cx.default_global::<PngSaves>().request_quit() {
                                    quit(cx);
                                }
                            });
                        }
                    })
                    .detach();
                }
            }
        })""",
        "look/app.rs exit-on-close for on-demand Spacebar preview",
    )
    replace_exact(
        lib,
        '        if cx.global::<settings::Settings>().directlook_enabled && std::env::var_os("RUSTYFILES_MULTI_INSTANCE").is_none() && !bar_preview && !elevated_one_shot {',
        '        if false && cx.global::<settings::Settings>().directlook_enabled && std::env::var_os("RUSTYFILES_MULTI_INSTANCE").is_none() && !bar_preview && !elevated_one_shot {',
        "disable eager directlook background daemon",
    )


def patch_ui_clutter(root: Path) -> None:
    ctx = root / "crates" / "rf-app" / "src" / "ctx_menu.rs"
    replace_exact(
        ctx,
        "        if mp.convert && !in_archive && let Some(rows) = convert_rows(items) {",
        "        if false && mp.convert && !in_archive && let Some(rows) = convert_rows(items) {",
        "ctx_menu convert",
    )
    replace_exact(
        ctx,
        "        if items.len() == 1\n            && items[0].extension().is_some_and(|e| e.eq_ignore_ascii_case(\"torrent\"))",
        "        if false\n            && items.len() == 1\n            && items[0].extension().is_some_and(|e| e.eq_ignore_ascii_case(\"torrent\"))",
        "ctx_menu torrent hyperdownload",
    )
    replace_exact(
        ctx,
        "        if full && mp.shelf && !in_archive {",
        "        if false && full && mp.shelf && !in_archive {",
        "ctx_menu shelf",
    )
    replace_exact(
        ctx,
        "        if !in_archive && crate::ferry::running(cx) {",
        "        if false && !in_archive && crate::ferry::running(cx) {",
        "ctx_menu ferry",
    )
    replace_exact(
        ctx,
        "        if !in_archive && !shares && !rf_win::ftp::is_remote(dir) && crate::addons::installed(crate::hyperdownload::ID).is_some() {",
        "        if false && !in_archive && !shares && !rf_win::ftp::is_remote(dir) && crate::addons::installed(crate::hyperdownload::ID).is_some() {",
        "ctx_menu download from link",
    )
    replace_exact(
        ctx,
        '                if !pinned("shelf") {',
        '                if false && !pinned("shelf") {',
        "ctx_menu view shelf",
    )

    fv = root / "crates" / "rf-app" / "src" / "folder_view.rs"
    replace_exact(
        fv,
        "        if !menu.convert_ring || self.ring.open.is_some() {",
        "        if true || !menu.convert_ring || self.ring.open.is_some() {",
        "folder_view disable convert ring open",
    )
    replace_exact(
        fv,
        "pub fn new(location: Location, places: Entity<Places>, images: Entity<ImageCache>, cx: &mut Context<Self>) -> Self {",
        "pub fn new(location: Location, places: Entity<Places>, images: Entity<ImageCache>, cx: &mut Context<Self>) -> Self {\n        let location = if matches!(location, Location::WhatsNew) { Location::Home } else { location };",
        "folder_view guard WhatsNew",
    )
    replace_exact(fv, "                        let ring_on = menu.convert_ring;", "                        let ring_on = false;", "folder_view ring_on = false")
    replace_exact(
        fv,
        """                    .when(!self.picking, |d| d.children(crate::suggest::invitation(p, now_ms, cx)))
                    // what makes the most of rustyfiles, until closed (suggest.rs)
                    .when(crate::suggest::quick_setup_shown(cx), |d| d.child(crate::suggest::quick_setup(p, avail, cx)).child(div().h_2()))""",
        "                    // Orbit removed invitation & quick_setup cards",
        "folder_view home clutter",
    )
    replace_exact(
        fv,
        """            .on_action(cx.listener(|this, _: &AddToShelf, _, cx| {
                let paths = this.selection_paths();
                if !paths.is_empty() {
                    cx.emit(FolderEvent::AddToShelf(paths));
                }
            }))""",
        "            .on_action(cx.listener(|_, _: &AddToShelf, _, _| {}))",
        "folder_view AddToShelf no-op",
    )

    lp = root / "crates" / "rf-app" / "src" / "layout_panel.rs"
    replace_exact(lp, '        .when(!pinned("shelf"), |el| {', '        .when(false && !pinned("shelf"), |el| {', "layout_panel shelf")

    tl = root / "crates" / "rf-app" / "src" / "toolbar_layout.rs"
    replace_exact(
        tl,
        'pub const DEFAULT: [&str; 36] = [\n    "new", "newfolder", SEP, "cut", "copy", "paste", "rename", "share", "ferry", "rotateleft", "rotateright", "delete", "props", "edit", "terminal", "terminaladmin", "hidden", "extensions", "dual", "shelf", "refresh",',
        'pub const DEFAULT: [&str; 34] = [\n    "new", "newfolder", SEP, "cut", "copy", "paste", "rename", "share", "rotateleft", "rotateright", "delete", "props", "edit", "terminal", "terminaladmin", "hidden", "extensions", "dual", "refresh",',
        "toolbar_layout DEFAULT",
    )
    replace_exact(
        tl,
        'pub const DEFAULT_EXPLORER: [&str; 39] = [\n    "new", "newfolder", SEP, "cut", "copy", "paste", "rename", "share", "ferry", "rotateleft", "rotateright", "delete", "edit", "terminal", "terminaladmin", "hidden", "extensions", "dual", "shelf", "refresh",',
        'pub const DEFAULT_EXPLORER: [&str; 37] = [\n    "new", "newfolder", SEP, "cut", "copy", "paste", "rename", "share", "rotateleft", "rotateright", "delete", "edit", "terminal", "terminaladmin", "hidden", "extensions", "dual", "refresh",',
        "toolbar_layout DEFAULT_EXPLORER",
    )

    cp = root / "crates" / "rf-app" / "src" / "command_palette.rs"
    replace_exact(cp, '        cmd!("Bağlantıdan indir…", "", L::Download, DownloadFromLink),\n', "", "command_palette DownloadFromLink")
    replace_exact(cp, '        cmd!("Rafa ekle", "Ctrl+Shift+S", L::Inbox, AddToShelf),\n', "", "command_palette AddToShelf")
    replace_exact(cp, '        cmd!("Rafı göster/gizle", "", L::Inbox, ToggleShelf),\n', "", "command_palette ToggleShelf")

    # Strip dead links to removed pages inside Sub::Privacy (keep Developer state API row only).
    sv = root / "crates" / "rf-app" / "src" / "settings_view.rs"
    replace_exact(
        sv,
        """    let rows: Vec<(Sub, Option<&'static str>, &'static str, String)> = vec![
        (Sub::Updates, Some("Güncellemeleri kendiliğinden denetle ve indir"), t!("Güncellemeleri kendiliğinden denetle ve indir"), format!("{} · GitHub", on(s.auto_update))),
        (Sub::Addons, None, t!("Eklenti listesi"), t!("Bir eklenti kuruluyken 6 saatte bir, eklenti mağazası açılınca da okunur").to_string()),
        // (addons_page::load_stats: the stars and downloads of each add-on's repository, asked of api.github.com when kept ones are
        // older than 12 hours)
        (Sub::Addons, None, t!("Eklentilerin yıldız ve indirme sayıları"), t!("Eklenti mağazası açılınca GitHub'dan okunur, en çok 12 saatte bir").to_string()),
        (Sub::DockLeft, None, t!("Hava durumu"), t!("Yalnızca Dock'ta bir şehir ya da konum seçiliyken Open-Meteo'dan alınır").to_string()),
        // (who sees this PC is the Ferry choice, not its switch: with "No one" or trusted devices only, the network at large does not)
        (Sub::Ferry, Some("Bu bilgisayarı kimler görebilir"), "Ferry", if s.ferry_enabled {
            let who = match s.ferry_visibility {
                crate::settings::FerryVisibility::Off => t!("Hiç kimse"),
                crate::settings::FerryVisibility::Trusted => t!("Yalnız güvenilir cihazlar"),
                crate::settings::FerryVisibility::Everyone => t!("Herkes (10 dakika)"),
            };
            format!("{} · {}: {}", on(true), t!("Bu bilgisayarı kimler görebilir"), who)
        } else {
            on(false).to_string()
        }),
        (Sub::HyperSearch, Some("Chrome ve Edge yer imlerini de ara"), t!("Chrome ve Edge yer imlerini de ara"), format!("{} · {}", on(s.quick_search_bookmarks), t!("Yer imleri bu bilgisayarda okunur, hiçbir yere gönderilmez"))),
        (Sub::Developer, Some("Betikler açık klasörleri okuyabilsin"), t!("Betikler açık klasörleri okuyabilsin"), on(s.state_api).to_string()),
        (Sub::LookWindow, Some("Explorer ve masaüstünde de Boşluk ile önizle"), t!("Explorer ve masaüstünde de Boşluk ile önizle"), format!("{} · {}", on(wide), t!("Açıkken bir klavye kancası Boşluk tuşunu her yerde dinler"))),
    ];""",
        """    let _ = wide;
    let rows: Vec<(Sub, Option<&'static str>, &'static str, String)> = vec![
        (Sub::Developer, Some("Betikler açık klasörleri okuyabilsin"), t!("Betikler açık klasörleri okuyabilsin"), on(s.state_api).to_string()),
    ];""",
        "Sub::Privacy strip dead links",
    )
    replace_exact(
        sv,
        'format!("HyperGlass ({})", t!("yalnızca GPU"))',
        'format!("Glass ({})", t!("yalnızca GPU"))',
        "settings_view HyperGlass hardcoded label",
    )


def patch_hot_reload(root: Path) -> None:
    st = root / "crates" / "rf-app" / "src" / "settings.rs"
    replace_exact(st, "        crate::cursor_blur::sync(self);", "        // Orbit disabled pointer blur helper", "settings cursor_blur::sync")
    replace_exact(st, "        crate::quick_search::sync(self);", "        // Orbit owns global search", "settings quick_search::sync")
    anchor = """pub(crate) fn changes() -> u64 {
    CHANGES.load(std::sync::atomic::Ordering::Relaxed)
}"""
    addition = """pub(crate) fn changes() -> u64 {
    CHANGES.load(std::sync::atomic::Ordering::Relaxed)
}

fn settings_stamp() -> Option<(std::time::SystemTime, u64)> {
    let meta = std::fs::metadata(path()?).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn apply_orbit_settings(disk: Settings, file: toml::Table, cx: &mut App) {
    let old = cx.global::<Settings>();
    let mut s = old.clone();
    let mut changed = false;
    {
        let mut baseline = BASELINE.lock();
        let base = baseline.get_or_insert_with(toml::Table::new);
        macro_rules! import {
            ($($field:ident),+ $(,)?) => {$(
                if s.$field != disk.$field {
                    s.$field = disk.$field;
                    changed = true;
                }
                let key = stringify!($field);
                if let Some(value) = file.get(key) {
                    base.insert(key.into(), value.clone());
                } else {
                    base.remove(key);
                }
            )+};
        }
        import!(theme, language, backdrop, accent_color, accent_active_tab, run_in_background,
            catch_explorer_windows, default_view, preview_open, directlook_enabled, show_hidden, show_extensions,
            calculate_folder_sizes, browse_archives, git_integration);
    }
    if !changed { return; }
    let theme_changed = s.theme != old.theme;
    let window_changed = window_theme_changed(old, &s)
        || old.language != s.language || old.backdrop != s.backdrop;
    let reload_preview = window_changed || s.run_in_background != old.run_in_background;
    s.apply_side_effects();
    cx.set_global(s);
    CHANGES.fetch_add(1, Ordering::Relaxed);
    if window_changed { apply_window_theme(cx); }
    if theme_changed {
        crate::icon_theme::clear_caches();
        crate::image_cache::clear_for_pack_change(cx);
    }
    if reload_preview {
        std::thread::spawn(|| { crate::look::ipc::send(crate::look::ipc::Msg::Reload, false); });
    }
    cx.refresh_windows();
}

pub fn watch_external_settings(cx: &mut App) {
    cx.spawn(async move |cx| {
        let mut last = None;
        loop {
            cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
            let now = cx.background_executor().spawn(async { settings_stamp() }).await;
            if now.is_none() || now == last { continue; }
            let generation = changes();
            let fresh = cx.background_executor().spawn(async move {
                let fresh = Settings::load_followed()?;
                (settings_stamp() == now).then_some(fresh)
            }).await;
            if let Some((s, file)) = fresh && changes() == generation {
                cx.update(|cx| apply_orbit_settings(s, file, cx));
                last = now;
            }
        }
    }).detach();
}"""
    replace_exact(st, anchor, addition, "settings hot-reload watcher")


def patch_rebrand_and_self_detect(root: Path) -> None:
    rc = root / "crates" / "rf-app" / "rustyfiles.rc"
    for old, new in [
        ('VALUE "FileDescription", "rustyfiles"', 'VALUE "FileDescription", "Orbit Files"'),
        ('VALUE "CompanyName", "Gelen Medya"', 'VALUE "CompanyName", "Smooth Orbit"'),
        ('VALUE "ProductName", "rustyfiles"', 'VALUE "ProductName", "Orbit Files"'),
        ('VALUE "OriginalFilename", "rustyfiles.exe"', 'VALUE "OriginalFilename", "OrbitFiles.exe"'),
        ('VALUE "InternalName", "rustyfiles"', 'VALUE "InternalName", "OrbitFiles"'),
    ]:
        replace_exact(rc, old, new, f"rustyfiles.rc {old}")

    for build_rel, desc_old, desc_new in [
        ("crates/rf-dialog/build.rs", '"rustyfiles Open and Save dialogs"', '"Orbit Files Open and Save dialogs"'),
        ("crates/rf-elevate/build.rs", '"rustyfiles helper for administrator jobs"', '"Orbit Files administrator helper"'),
        ("crates/rf-launcher/build.rs", r'\"rustyfiles launcher\"', r'\"Orbit Files launcher\"'),
    ]:
        bp = root / build_rel
        replace_exact(bp, desc_old, desc_new, f"{build_rel} desc")
        replace_all(bp, r'\"Gelen Medya\"', r'\"Smooth Orbit\"', f"{build_rel} company")
        replace_all(bp, r'\"rustyfiles\"', r'\"Orbit Files\"', f"{build_rel} product")

    replace_exact(root / "crates/rf-app/src/background.rs", 'tooltip: "rustyfiles".into(),', 'tooltip: "Orbit Files".into(),', "background tray tooltip")
    replace_exact(root / "crates/rf-win/src/tray.rs", 'ensure_icon(hwnd, "rustyfiles")', 'ensure_icon(hwnd, "Orbit Files")', "tray notify tooltip")
    replace_exact(root / "crates/rf-win/src/portable.rs", '&PROPVARIANT::from("rustyfiles")', '&PROPVARIANT::from("Orbit Files")', "portable relaunch display name")
    replace_exact(
        root / "crates/rf-win/src/portable.rs",
        """            if let Some(root) = dir.parent() {
                fill_new(root, &dir);
            }""",
        "            // Smooth Orbit owns this portable profile.",
        "isolated Orbit profile",
    )
    replace_exact(root / "crates/rf-win/src/shell_window.rs", 'Ok(BSTR::from("rustyfiles"))', 'Ok(BSTR::from("Orbit Files"))', "shell_window Name")
    replace_all(root / "crates/rf-win/src/taskbar_pin.rs", 'programs.join("rustyfiles.lnk")', 'programs.join("Orbit Files.lnk")', "taskbar_pin lnk")
    replace_all(root / "crates/rf-win/src/taskbar_pin.rs", 'programs.join("rustyfiles (portable).lnk")', 'programs.join("Orbit Files (portable).lnk")', "taskbar_pin portable lnk")
    replace_exact(root / "crates/rf-app/src/bookmarks_bar.rs", '"rustyfiles-bookmarks.html"', '"orbit-files-bookmarks.html"', "bookmarks export filename")
    replace_exact(root / "crates/rf-app/src/quick_search.rs", '"rustyfiles HyperSearch"', '"Orbit Search"', "quick_search tooltip")

    ewin = root / "crates/rf-elevate/src/win.rs"
    replace_all(ewin, '"rustyfiles — помощник администратора"', '"Orbit Files — помощник администратора"', "rf-elevate RU title")
    replace_all(ewin, '"rustyfiles yönetici yardımcısı"', '"Orbit Files yönetici yardımcısı"', "rf-elevate TR title")
    replace_all(ewin, '"rustyfiles 管理员辅助程序"', '"Orbit Files 管理员辅助程序"', "rf-elevate ZH-CN title")
    replace_all(ewin, '"rustyfiles 系統管理員輔助程式"', '"Orbit Files 系統管理員輔助程式"', "rf-elevate ZH-TW title")
    replace_all(ewin, '"rustyfiles administrator helper"', '"Orbit Files administrator helper"', "rf-elevate EN title")

    dfm = root / "crates/rf-win/src/default_fm.rs"
    replace_exact(dfm, 'app.set_string("ApplicationName", "rustyfiles")?;', 'app.set_string("ApplicationName", "Orbit Files")?;', "default_fm app name")
    replace_exact(dfm, 'app.set_string("ApplicationCompany", "rustyfiles")?;', 'app.set_string("ApplicationCompany", "Smooth Orbit")?;', "default_fm app company")
    replace_exact(dfm, 'caps.set_string("ApplicationName", "rustyfiles")?;', 'caps.set_string("ApplicationName", "Orbit Files")?;', "default_fm caps name")
    replace_exact(
        dfm,
        """    if command.to_lowercase().contains("rustyfiles") {
        return None;
    }""",
        """    let cmd_lo = command.to_lowercase();
    if cmd_lo.contains("rustyfiles") || cmd_lo.contains("orbitfiles") {
        return None;
    }""",
        "default_fm other_handler check",
    )
    replace_exact(
        dfm,
        'exe.to_lowercase().contains("rustyfiles").then(|| exe.into())',
        '{ let lo = exe.to_lowercase(); (lo.contains("rustyfiles") || lo.contains("orbitfiles")).then(|| exe.into()) }',
        "default_fm registered_exe",
    )
    replace_exact(
        dfm,
        'None if verb_command(classes_root, r"Folder\\shell\\explore").is_some_and(|c| c.to_lowercase().contains("rustyfiles")) => {',
        'None if verb_command(classes_root, r"Folder\\shell\\explore").is_some_and(|c| { let lo = c.to_lowercase(); lo.contains("rustyfiles") || lo.contains("orbitfiles") }) => {',
        "default_fm heal",
    )

    dfmu = root / "crates/rf-win/src/default_fm_undo.rs"
    replace_exact(
        dfmu,
        'verb_command(classes_root, verb).is_some_and(|v| v.to_lowercase().contains("rustyfiles"))',
        'verb_command(classes_root, verb).is_some_and(|v| { let lo = v.to_lowercase(); lo.contains("rustyfiles") || lo.contains("orbitfiles") })',
        "default_fm_undo ours",
    )
    replace_exact(
        dfmu,
        '.map(|v| v.to_lowercase().contains("rustyfiles"))',
        '.map(|v| { let lo = v.to_lowercase(); lo.contains("rustyfiles") || lo.contains("orbitfiles") })',
        "default_fm_undo is_enabled",
    )

    replace_exact(
        root / "crates/rf-win/src/holders.rs",
        'const OURS: [&str; 4] = ["rustyfiles.exe", "directlook.exe",',
        'const OURS: [&str; 5] = ["orbitfiles.exe", "rustyfiles.exe", "directlook.exe",',
        "holders OURS",
    )
    replace_exact(
        root / "crates/rf-win/src/neighbours.rs",
        'if !exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("rustyfiles.exe")) {',
        'if !exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("orbitfiles.exe") || n.eq_ignore_ascii_case("rustyfiles.exe")) {',
        "neighbours exe check",
    )
    replace_exact(
        root / "crates/rf-win/src/app_icon.rs",
        'Path::new(target).file_name().is_some_and(|n| n.eq_ignore_ascii_case("rustyfiles.exe"))',
        'Path::new(target).file_name().is_some_and(|n| n.eq_ignore_ascii_case("orbitfiles.exe") || n.eq_ignore_ascii_case("rustyfiles.exe"))',
        "app_icon points_at_us",
    )
    replace_exact(
        root / "crates/rf-dialog/src/ipc.rs",
        """    let exe = Some(dir.join("rustyfiles.exe"))
        .filter(|p| p.exists())
        .or_else(|| std::fs::read_to_string(dir.join("rustyfiles-exe.txt")).ok().map(|s| PathBuf::from(s.trim())).filter(|p| p.exists()));""",
        """    let exe = Some(dir.join("OrbitFiles.exe"))
        .filter(|p| p.exists())
        .or_else(|| Some(dir.join("rustyfiles.exe")).filter(|p| p.exists()))
        .or_else(|| std::fs::read_to_string(dir.join("rustyfiles-exe.txt")).ok().map(|s| PathBuf::from(s.trim())).filter(|p| p.exists()));""",
        "rf-dialog ipc OrbitFiles.exe",
    )
    replace_exact(
        root / "crates/rf-app/src/look/app.rs",
        '            let _ = std::process::Command::new(me.with_file_name("rustyfiles.exe")).arg("--settings=preview/directlook").spawn();',
        '            let _ = crate::workspace::open_orbit_settings();',
        "look/app.rs settings redirect",
    )
    replace_exact(
        root / "crates/rf-app/src/look/app.rs",
        "        if let Ok(me) = std::env::current_exe() {",
        "        if let Ok(_me) = std::env::current_exe() {",
        "look/app.rs unused me",
    )
    replace_all(
        root / "crates/rf-app/src/bench.rs",
        'let exe = std::env::current_exe().map(|p| p.with_file_name("rustyfiles.exe")).unwrap_or_default();',
        'let exe = std::env::current_exe().map(|p| p.with_file_name("OrbitFiles.exe")).unwrap_or_default();',
        "bench.rs OrbitFiles.exe",
        2,
    )
    sg = root / "crates/rf-shellguard/build.rs"
    if sg.is_file():
        replace_exact(sg, r'VALUE \"CompanyName\", \"Gelen Medya\"', r'VALUE \"CompanyName\", \"Smooth Orbit\"', "rf-shellguard company")
        replace_exact(sg, r'VALUE \"ProductName\", \"rustyfiles\"', r'VALUE \"ProductName\", \"Orbit Files\"', "rf-shellguard product")
    replace_exact(
        root / "crates/rf-app/src/look/ipc.rs",
        """    let p = me.with_file_name(format!("rustyfiles{}", std::env::consts::EXE_SUFFIX));
    Some(if p.exists() { p } else { me })""",
        """    let orbit = me.with_file_name(format!("OrbitFiles{}", std::env::consts::EXE_SUFFIX));
    if orbit.exists() {
        return Some(orbit);
    }
    let p = me.with_file_name(format!("rustyfiles{}", std::env::consts::EXE_SUFFIX));
    Some(if p.exists() { p } else { me })""",
        "look/ipc.rs OrbitFiles.exe",
    )
    replace_exact(
        root / "crates/rf-app/src/look/viewers/archive.rs",
        '        let exe = std::env::current_exe().map(|e| e.with_file_name("rustyfiles.exe"));',
        '        let exe = crate::look::ipc::exe().ok_or("no exe");',
        "look/viewers/archive.rs OrbitFiles.exe",
    )

    locales_dir = root / "crates/rf-app/locales"
    json_files = 0
    for jf in sorted(locales_dir.glob("*.json")):
        if jf.name.startswith("_"):
            continue
        data = json.loads(jf.read_text(encoding="utf-8"))
        patched = patch_json_values(data)
        if patched != data:
            jf.write_text(json.dumps(patched, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
            json_files += 1

    i18n_en = root / "crates/rf-app/src/i18n_en.rs"
    en_lines = i18n_en.read_text(encoding="utf-8").splitlines(keepends=True)
    pair_re = re.compile(r'^(\s*\("(?:[^"\\]|\\.)*",\s*")((?:[^"\\]|\\.)*)("\),\s*\r?\n?)$')
    en_changed = 0
    for idx, line in enumerate(en_lines):
        m = pair_re.match(line)
        if m:
            new_val = rebrand_text(m.group(2))
            if new_val != m.group(2):
                en_lines[idx] = f"{m.group(1)}{new_val}{m.group(3)}"
                en_changed += 1
    i18n_en.write_text("".join(en_lines), encoding="utf-8")
    if not json_files or not en_changed:
        raise SystemExit("[patch_orbit_files] No translation values found")
    print(f"[patch_orbit_files] Rebranded {json_files} locale JSON files and {en_changed} i18n_en.rs entries.")


def verify_branding(root: Path) -> None:
    forbidden = re.compile(
        r"(rustyfiles|gelen\s*medya|hyperglass|\bdirectlook\b|\bferry\b|"
        r"\bhypersearch\b|\bhypermouse\b|\bhyperisland\b|\bhyperdownload\b|"
        r"\bhypertask\b|\bhyperdrive\b|\bhypersnip\b|\binalterm\b)",
        re.IGNORECASE,
    )
    leaks = []
    for rel in ("crates/rf-app/locales/ru-RU.json", "crates/rf-app/locales/en-GB.json"):
        data = json.loads((root / rel).read_text(encoding="utf-8"))
        for k, v in data.items():
            if not isinstance(v, str):
                continue
            cleaned = BRAND_SKIP_RE.sub("", v)
            if forbidden.search(cleaned):
                leaks.append(f"{rel}:{k}: {v[:90]}")
    if leaks:
        raise SystemExit("[patch_orbit_files] Brand leaks remain:\n" + "\n".join(leaks[:20]))
    print("[patch_orbit_files] Verified 0 user-visible brand leaks in ru-RU & en-GB locales.")


def main() -> int:
    if len(sys.argv) != 2:
        raise SystemExit("Usage: patch_orbit_files.py <rustyfiles-src-root>")
    root = Path(sys.argv[1]).resolve()
    for rel in (
        "crates/rf-app/src/settings_nav.rs",
        "crates/rf-app/src/settings_overview.rs",
        "crates/rf-app/src/settings_changed.rs",
        "crates/rf-app/src/settings_view.rs",
        "crates/rf-app/src/workspace.rs",
        "crates/rf-app/src/lib.rs",
        "crates/rf-app/src/settings.rs",
        "crates/rf-settings/src/lib.rs",
    ):
        if not (root / rel).is_file():
            raise SystemExit(f"[patch_orbit_files] Missing expected file: {rel}")

    patch_settings_nav(root)
    patch_settings_overview_and_changed(root)
    patch_settings_view_clutter(root)
    patch_settings_defaults(root)
    patch_workspace(root)
    patch_lib_rs(root)
    patch_ui_clutter(root)
    patch_hot_reload(root)
    patch_rebrand_and_self_detect(root)
    verify_branding(root)

    res = Path(__file__).resolve().parents[1] / "crates/shell/res"
    rc = root / "crates/rf-app/rustyfiles.rc"
    for kind in ("FILEVERSION", "PRODUCTVERSION"):
        replace_exact(rc, f"{kind} 0,1,0,0", f"{kind} 1,7,1,0", kind)
    for kind in ("FileVersion", "ProductVersion"):
        replace_exact(rc, f'VALUE "{kind}", "0.1.0"', f'VALUE "{kind}", "1.7.1"', kind)
    files_ico = (res / "orbit-files.ico").read_bytes()
    (root / "crates/rf-app/assets/rustyfiles.ico").write_bytes(files_ico)
    (root / "crates/rf-app/assets/directlook.ico").write_bytes(files_ico)
    if (res / "orbit-files.png").is_file():
        (root / "crates/rf-app/assets/rustyfiles.png").write_bytes((res / "orbit-files.png").read_bytes())
    if (res / "orbit-files.svg").is_file():
        svg_bytes = (res / "orbit-files.svg").read_bytes()
        (root / "crates/rf-app/assets/rustyfiles-small.svg").write_bytes(svg_bytes)
        (root / "crates/rf-app/assets/directlook.svg").write_bytes(svg_bytes)
        (root / "crates/rf-app/assets/directlook-small.svg").write_bytes(svg_bytes)
    # Bump workspace & Cargo.lock crate versions to 1.7.0 so all Orbit Files binaries/DLLs
    # report 1.7.0 cleanly under --locked builds.
    ws_toml = root / "Cargo.toml"
    replace_exact(ws_toml, 'version = "1.3.5"', 'version = "1.7.1"', "workspace version 1.7.1")
    lock_path = root / "Cargo.lock"
    if lock_path.is_file():
        lock_txt = lock_path.read_text(encoding="utf-8")
        for pkg in (
            "rf-core", "rf-win", "rf-startup", "rf-glass", "rf-linux", "rf-app", "rf-ui",
            "rf-i18n", "rf-settings", "rf-nearby", "rf-archive", "rf-dialog", "rf-shellguard",
            "rf-elevate", "rf-launcher", "rf-player", "rustdecoder", "rf-jxl", "rf-convert",
            "gpustress", "rustyfiles",
        ):
            lock_txt = lock_txt.replace(
                f'name = "{pkg}"\nversion = "1.3.5"',
                f'name = "{pkg}"\nversion = "1.7.1"',
            )
        lock_path.write_text(lock_txt, encoding="utf-8")
    print("[patch_orbit_files] Applied deep Orbit Files 1.7.0 patches successfully.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
