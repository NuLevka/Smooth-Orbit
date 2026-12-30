#!/usr/bin/env python3
"""Deep Orbit Files integration patch for RustyFiles v1.3.5 (MIT).

- Redirects every built-in Settings entry point to Smooth Orbit (`../../smooth.exe --settings files`).
- Strips duplicate shell/dock/updater/add-on/store/ferry/shelf/converter/promo/nag UI and daemons.
- Rebrands user-visible strings, Win32 VERSIONINFO, tray tooltip, and all localization values to Orbit Files
  while preserving FNV-1a translation keys and internal IPC/helper filenames.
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
    r"rustyfiles-launcher\.exe|rustyfiles-exe\.txt|rustyfiles\.log|rustyfiles\.toml|"
    r"rustyfiles:settings|rustyfiles-shell:|RUSTYFILES_[A-Z0-9_]+|"
    r"https?://[^\s\"')]*rustyfiles[^\s\"')]*|gelenmedya/rustyfiles)",
    re.IGNORECASE,
)


def rebrand_text(s: str) -> str:
    """Replace user-visible RustyFiles brand mentions with Orbit Files while protecting technical tokens."""
    if "rustyfiles" not in s.lower() and "gelen medya" not in s.lower():
        return s
    placeholders: list[str] = []

    def stash(m: re.Match[str]) -> str:
        placeholders.append(m.group(0))
        return f"\x00P{len(placeholders) - 1}\x00"

    protected = BRAND_SKIP_RE.sub(stash, s)
    protected = re.sub(r"\brustyfiles\.exe\b", "OrbitFiles.exe", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\brustyfiles\.lnk\b", "Orbit Files.lnk", protected, flags=re.IGNORECASE)
    protected = re.sub(r"\brustyfiles\b", "Orbit Files", protected, flags=re.IGNORECASE)
    protected = re.sub(r"Gelen Medya", "Smooth Orbit", protected, flags=re.IGNORECASE)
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
        ('preview_pdf_own: cfg!(target_os = "linux"),', "preview_pdf_own: true,"),
        ("hide_app_name_in_title: false,", "hide_app_name_in_title: true,"),
        ("quick_search: true,", "quick_search: false,"),
        ("directlook_enabled: true,", "directlook_enabled: false,"),
        ("hypersnip_snip: true,", "hypersnip_snip: false,"),
        ("donate_never: false,", "donate_never: true,"),
        ("tips_off: false,", "tips_off: true,"),
        ("star_asked: false,", "star_asked: true,"),
        ("quick_setup_closed: false,", "quick_setup_closed: true,"),
        ("hide_tray_icon: false,", "hide_tray_icon: true,"),
        ("            convert: true,", "            convert: false,"),
        ("            convert_ring: true,", "            convert_ring: false,"),
        ("            shelf: true,", "            shelf: false,"),
    ]
    for old, new in replacements:
        replace_exact(lib, old, new, f"default {old.strip()}")


def patch_workspace(root: Path) -> None:
    ws = root / "crates" / "rf-app" / "src" / "workspace.rs"

    # 1. Add open_orbit_settings() helper and redirect show_settings().
    old_show = """pub fn show_settings(cx: &mut App) -> bool {
    let list = cx.try_global::<OpenWorkspaces>().map(|g| g.0.clone()).unwrap_or_default();
    let mut fallback: Option<(AnyWindowHandle, Entity<Workspace>)> = None;
    for (handle, ws) in list.into_iter().rev() {
        let Some(ws) = ws.upgrade() else { continue };
        let (is_picker, tab) = {
            let w = ws.read(cx);
            // (an Open/Save picker is another app's dialog, as in `route_ipc_shown`)
            (w.picker.is_some(), w.tabs.iter().position(|t| matches!(t.view().read(cx).location(), Location::Settings)))
        };
        if is_picker {
            continue;
        }
        if fallback.is_none() {
            fallback = Some((handle, ws.clone()));
        }
        let Some(tab) = tab else { continue };
        let shown = handle
            .update(cx, |_, window, cx| {
                ws.update(cx, |w, cx| w.activate(tab, window, cx));
                come_to_front(window);
            })
            .is_ok();
        if shown {
            return true;
        }
    }
    if let Some((handle, ws)) = fallback {
        let shown = handle
            .update(cx, |_, window, cx| {
                ws.update(cx, |w, cx| w.open_tab(Location::Settings, window, cx));
                come_to_front(window);
            })
            .is_ok();
        if shown {
            return true;
        }
    }
    crate::open_main_window_made(Some(Location::Settings), None, None, cx)
}"""
    new_show = """/// Opens Smooth Orbit's unified Settings directly on the File manager page (`../../smooth.exe --settings files`).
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

pub fn show_settings(_cx: &mut App) -> bool {
    open_orbit_settings()
}"""
    replace_exact(ws, old_show, new_show, "show_settings")

    # 2. Intercept add_quiet_tab, open_tab_beside, open_tab, navigate.
    replace_exact(
        ws,
        """    pub(crate) fn add_quiet_tab(&mut self, loc: Location, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.new_view(loc, window, cx);
        self.tabs.push(Tab::new(view));
    }""",
        """    pub(crate) fn add_quiet_tab(&mut self, loc: Location, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(loc, Location::Settings) {
            return;
        }
        let view = self.new_view(loc, window, cx);
        self.tabs.push(Tab::new(view));
    }""",
        "add_quiet_tab redirect",
    )
    replace_exact(
        ws,
        """    fn open_tab_beside(&mut self, loc: Location, select: Option<String>, front: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.narrow_sidebar_open = false;""",
        """    fn open_tab_beside(&mut self, loc: Location, select: Option<String>, front: bool, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(loc, Location::Settings) {
            open_orbit_settings();
            return;
        }
        self.narrow_sidebar_open = false;""",
        "open_tab_beside redirect",
    )
    replace_exact(
        ws,
        """    pub fn open_tab(&mut self, loc: Location, window: &mut Window, cx: &mut Context<Self>) {
        // Settings, the Recycle Bin and HyperDownload's page are one tab per window: a second request goes to the tab that is there""",
        """    pub fn open_tab(&mut self, loc: Location, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(loc, Location::Settings) {
            open_orbit_settings();
            return;
        }
        // Settings, the Recycle Bin and HyperDownload's page are one tab per window: a second request goes to the tab that is there""",
        "open_tab redirect",
    )
    replace_exact(
        ws,
        """    fn navigate(&mut self, loc: Location, window: &mut Window, cx: &mut Context<Self>) {
        self.narrow_sidebar_open = false;""",
        """    fn navigate(&mut self, loc: Location, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(loc, Location::Settings) {
            open_orbit_settings();
            return;
        }
        self.narrow_sidebar_open = false;""",
        "navigate redirect",
    )

    # 3. Strip command bar ferry/shelf, sidebar HyperDownload, statusbar update pills, star/donate/tip strips, ToggleShelf.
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
    replace_exact(root / "crates/rf-core/src/history.rs",
                  '"rustyfiles:downloads" => Some(Location::Downloads),',
                  '"rustyfiles:downloads" => Some(Location::Home),', "legacy HyperDownload tab")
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

    # Old saved tabs should not launch settings on every startup.
    replace_exact(root / "crates/rf-core/src/history.rs",
                  '"rustyfiles:settings" => Some(Location::Settings),',
                  '"rustyfiles:settings" => Some(Location::Home),', "legacy session")
    replace_all(ws, '"Downloads - rustyfiles"', '"Downloads - Orbit Files"', "title tests")
    # 4. Window title rebrand.
    replace_exact(
        ws,
        'if hide_app_name { label.to_string() } else { format!("{label} - rustyfiles") }',
        'if hide_app_name { label.to_string() } else { format!("{label} - Orbit Files") }',
        "window_title_for",
    )


def patch_lib_rs(root: Path) -> None:
    lib = root / "crates" / "rf-app" / "src" / "lib.rs"
    # Only the host owns Win+E and the decision to change Windows associations.
    replace_exact(lib, "    shell::keylayer::watch_main(cx);", "    // Win+E belongs to Smooth Orbit.", "one Win+E owner")
    replace_exact(lib,
        '    let registers = pick.is_none() && !dock && !switcher_preview && std::env::var_os("RUSTYFILES_CONFIG_DIR").is_none() && !portable_beside_installed;',
        '    let registers = false; // Never adopt another installation’s folder or dialog registrations.',
        "no startup registry repair")
    replace_exact(lib, '                    "rustyfiles",', '                    "Orbit Files",', "elevated instance title")
    installer = lib.with_name("installer.rs")
    replace_exact(installer, '"velopack.rustyfiles"', '"SmoothOrbit.Files"', "application ID")
    replace_exact(installer, '"velopack.rustyfiles.portable"', '"SmoothOrbit.Files"', "portable application ID")
    replace_all(lib.with_name("workspace.rs"), '"test1 - rustyfiles"', '"test1 - Orbit Files"', "named title tests")
    replace_exact(lib.with_name("toolbar_layout.rs"), '&s(&["dual", "shelf"])[..]', '&s(&["dual"])[..]', "removed shelf test")
    replace_exact(lib, "    installer::startup();", "    // Orbit owns installation and updates.", "Velopack")
    replace_exact(lib, "    dock::control::start_if_wanted(&s);", "    // Orbit owns dock: let _ = &s;", "dock::control::start_if_wanted")
    replace_exact(lib, "    ferry::init(cx);", "    // Orbit owns file transfer", "ferry::init")
    replace_exact(lib, "        hyperdrive::apply(cx.global::<settings::Settings>().hyperdrive_enabled, cx);", "        // Orbit disabled hyperdrive", "hyperdrive::apply")
    replace_exact(lib, "        installer::count_window_from_none(cx);", "        // Orbit disabled start nag counter", "count_window_from_none")
    replace_exact(lib, "            whats_new::offer(cx);", "            // Orbit disabled What's New tab", "whats_new::offer")
    replace_exact(
        lib,
        "    let open_look_settings = settings_arg.is_some();",
        """    if settings_arg.is_some() || std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--settings")) {
        workspace::open_orbit_settings();
        return;
    }
    let open_look_settings = false;""",
        "early --settings CLI redirect",
    )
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
        lib,
        '        if cx.global::<settings::Settings>().directlook_enabled && std::env::var_os("RUSTYFILES_MULTI_INSTANCE").is_none() && !bar_preview && !elevated_one_shot {',
        '        if false && cx.global::<settings::Settings>().directlook_enabled && std::env::var_os("RUSTYFILES_MULTI_INSTANCE").is_none() && !bar_preview && !elevated_one_shot {',
        "disable eager directlook background daemon",
    )


def patch_ui_clutter(root: Path) -> None:
    notices = root / "crates" / "rf-app" / "src" / "notices.rs"
    replace_exact(
        notices,
        "                crate::settings_view::open_place(notice.place(), cx);",
        "                crate::workspace::open_orbit_settings();",
        "notices open_place redirect",
    )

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
    for signature, guard in (
        ("pub fn new(location: Location, places: Entity<Places>, images: Entity<ImageCache>, cx: &mut Context<Self>) -> Self {",
         "let location = if matches!(location, Location::Settings | Location::WhatsNew) { Location::Home } else { location };"),
        ("pub fn navigate(&mut self, to: Location, cx: &mut Context<Self>) {",
         "if matches!(to, Location::Settings) { crate::workspace::open_orbit_settings(); return; }"),
    ):
        replace_exact(fv, signature, signature + "\n        " + guard, "guard folder view " + signature)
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


def patch_hot_reload(root: Path) -> None:
    st = root / "crates" / "rf-app" / "src" / "settings.rs"
    replace_exact(st, "        crate::quick_search::sync(self);", "        // Orbit owns global search", "settings quick_search::sync")
    # Append external reload + watcher right after `pub(crate) fn changes() -> u64 { ... }`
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

/// Apply only Orbit-managed keys. Preserve pending local tab, bookmark and window changes.
/// The corresponding baseline entries move with the imported fields so a later save cannot revert them.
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
            catch_explorer_windows, default_view, preview_open, show_hidden, show_extensions,
            calculate_folder_sizes, browse_archives, git_integration);
    }
    if !changed { return; }
    let theme_changed = s.theme != old.theme;
    let window_changed = window_theme_changed(old, &s)
        || old.language != s.language || old.backdrop != s.backdrop;
    let reload_preview = window_changed || s.run_in_background != old.run_in_background;
    if s.catch_explorer_windows != old.catch_explorer_windows {
        crate::background::sync_explorer_catch(s.catch_explorer_windows);
    }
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

/// One reader, no overlapping reloads. Retry transient read errors, discard stale snapshots.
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
    # Win32 resources & manifests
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

    # User-visible strings in code
    replace_exact(root / "crates/rf-app/src/background.rs", 'tooltip: "rustyfiles".into(),', 'tooltip: "Orbit Files".into(),', "background tray tooltip")
    replace_exact(root / "crates/rf-win/src/tray.rs", 'ensure_icon(hwnd, "rustyfiles")', 'ensure_icon(hwnd, "Orbit Files")', "tray notify tooltip")
    replace_exact(
        root / "crates/rf-win/src/portable.rs",
        '&PROPVARIANT::from("rustyfiles")',
        '&PROPVARIANT::from("Orbit Files")',
        "portable relaunch display name",
    )
    # Never import another application's settings from AppData or an adjacent portable folder.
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

    # rf-elevate UAC/USB dialogs (preserve task prefix `"rustyfiles helper "`)
    ewin = root / "crates/rf-elevate/src/win.rs"
    replace_all(ewin, '"rustyfiles — помощник администратора"', '"Orbit Files — помощник администратора"', "rf-elevate RU title")
    replace_all(ewin, '"rustyfiles yönetici yardımcısı"', '"Orbit Files yönetici yardımcısı"', "rf-elevate TR title")
    replace_all(ewin, '"rustyfiles 管理员辅助程序"', '"Orbit Files 管理员辅助程序"', "rf-elevate ZH-CN title")
    replace_all(ewin, '"rustyfiles 系統管理員輔助程式"', '"Orbit Files 系統管理員輔助程式"', "rf-elevate ZH-TW title")
    replace_all(ewin, '"rustyfiles administrator helper"', '"Orbit Files administrator helper"', "rf-elevate EN title")

    # default_fm.rs rebrand + OrbitFiles self-detection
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

    # Self-detection fixes for OrbitFiles.exe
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

    # Patch all localization JSON values ONLY (never FNV-1a hash keys!).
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

    # Patch crates/rf-app/src/i18n_en.rs — ONLY the 2nd string literal (English value) of each tuple!
    i18n_en = root / "crates/rf-app/src/i18n_en.rs"
    en_lines = i18n_en.read_text(encoding="utf-8").splitlines(keepends=True)
    # Match `("key", "value"),` respecting escaped quotes.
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


def main() -> int:
    if len(sys.argv) != 2:
        raise SystemExit("Usage: patch_orbit_files.py <rustyfiles-src-root>")
    root = Path(sys.argv[1]).resolve()
    for rel in (
        "crates/rf-app/src/settings_nav.rs",
        "crates/rf-settings/src/lib.rs",
        "crates/rf-app/src/workspace.rs",
        "crates/rf-app/src/lib.rs",
        "crates/rf-app/src/settings.rs",
    ):
        if not (root / rel).is_file():
            raise SystemExit(f"[patch_orbit_files] Missing expected file: {rel}")

    patch_settings_nav(root)
    patch_settings_defaults(root)
    patch_workspace(root)
    patch_lib_rs(root)
    patch_ui_clutter(root)
    patch_hot_reload(root)
    patch_rebrand_and_self_detect(root)
    res = Path(__file__).resolve().parents[1] / "crates/shell/res"
    (root / "crates/rf-app/assets/rustyfiles.ico").write_bytes((res / "smooth.ico").read_bytes())
    rc = root / "crates/rf-app/rustyfiles.rc"
    rc.write_text(rc.read_text(encoding="utf-8").replace("0,1,0,0", "1,6,0,0").replace('"0.1.0"', '"1.6.0"'), encoding="utf-8")
    print("[patch_orbit_files] Applied deep Orbit Files patches successfully.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
