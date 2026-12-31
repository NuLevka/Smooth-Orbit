#!/usr/bin/env python3
"""Deep Orbit Task Manager integration patch for Argus v0.10.1 (AGPL-3.0).

- Keeps a clean, stripped Settings UI inside Orbit Task Manager (language/theme/appearance, startup page,
  privilege/admin/service/kernel sensors, motion/graphics, sampling/history/units, process rules, config transfer)
  AND adds a button to open Smooth Orbit's unified settings (`../smooth.exe --settings taskmgr`).
- Strips duplicate/dead Components (tray monitor, desktop monitor, taskbar monitor), About, Updater,
  What's New, Onboarding, global Hotkey, AI/MCP access, language plugins store, Windows Task Manager
  replacement toggle, portable cleanup nags, and upstream links.
- Rebrands manifest, hardcoded UI/export/error strings, and all localization JSON string values to
  Orbit Task Manager (preserving JSON keys and internal `Argus Privileged` / `argus-taskmgr-*` identifiers).
- Adds `accentColor` override support and 1-second live hot-reload for `settings.json`.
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
        raise SystemExit(f"[patch_orbit_taskmgr] Expected 1 match for {label} in {path}, found {count}")
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def remove_block(path: Path, start: str, end: str) -> None:
    text = path.read_text(encoding="utf-8")
    if text.count(start) != 1 or text.count(end) != 1:
        raise SystemExit(f"Unexpected source markers in {path}: {start}, {end}")
    replace_exact(path, text[text.index(start):text.index(end, text.index(start))], "", start)


PROTECT_RE = re.compile(
    r"(Argus Privileged|argus-taskmgr-[a-z0-9_-]+(?:\.exe)?|argus-service(?:\.exe)?|"
    r"argus-admin(?:\.exe)?|argus\.exe|argus --mcp|https?://[^\s\"')]*argus[^\s\"')]*|"
    r"Ray-lea/Argus|argustask\.com)",
    re.IGNORECASE,
)


def rebrand_value(s: str) -> str:
    if "argus" not in s.lower():
        return s
    stashed: list[str] = []

    def hide(m: re.Match[str]) -> str:
        stashed.append(m.group(0))
        return f"\x00A{len(stashed) - 1}\x00"

    out = PROTECT_RE.sub(hide, s)
    out = re.sub(r"\bArgus\b", "Orbit Task Manager", out, flags=re.IGNORECASE)
    for i, orig in enumerate(stashed):
        out = out.replace(f"\x00A{i}\x00", orig)
    return out


def patch_json_values(obj):
    if isinstance(obj, str):
        return rebrand_value(obj)
    if isinstance(obj, list):
        return [patch_json_values(v) for v in obj]
    if isinstance(obj, dict):
        return {k: patch_json_values(v) for k, v in obj.items()}
    return obj


def patch_manifest(root: Path) -> None:
    manifest_path = root / "resources" / "app.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    data["productName"] = "Orbit Task Manager"
    data["identifier"] = "dev.smoothorbit.taskmanager"
    data["publisher"] = "Smooth Orbit"
    data["homepage"] = "https://github.com/NuLevka/Smooth-Orbit"
    data["community"] = {}
    manifest_path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def patch_settings_and_pages(root: Path) -> None:
    # 1. Shrink PAGES from 9 -> 7 (drop Components and About, keep clean Settings inside Orbit Task Manager).
    frontend = root / "src-gpui" / "src" / "frontend.rs"
    old_pages = """const PAGES: [(Page, &str); 9] = [
    (Page::Processes, "ProcessesIcon"),
    (Page::Performance, "PulseIcon"),
    (Page::Services, "ServicesIcon"),
    (Page::Startup, "PowerIcon"),
    (Page::Network, "GlobeIcon"),
    (Page::History, "HistoryIcon"),
    (Page::Components, "ComponentsIcon"),
    (Page::Settings, "SettingsIcon"),
    (Page::About, "InfoIcon"),
];"""
    new_pages = """const PAGES: [(Page, &str); 7] = [
    (Page::Processes, "ProcessesIcon"),
    (Page::Performance, "PulseIcon"),
    (Page::Services, "ServicesIcon"),
    (Page::Startup, "PowerIcon"),
    (Page::Network, "GlobeIcon"),
    (Page::History, "HistoryIcon"),
    (Page::Settings, "SettingsIcon"),
];"""
    replace_exact(frontend, old_pages, new_pages, "PAGES array")

    replace_exact(
        frontend,
        "                let saved = host.settings().get();\n                theme::apply(",
        "                let saved = host.settings().get();\n                theme::set_accent_override(saved.accent_color.clone());\n                theme::apply(",
        "frontend initial accent override",
    )

    # 2. Restrict Ctrl+Tab cycling to live data pages + Settings.
    page_rs = root / "crates" / "argus-view-logic" / "src" / "page.rs"
    old_cycle = """    pub const fn cycle(self, back: bool) -> Page {
        let count = Page::ALL.len();
        let step = if back { count - 1 } else { 1 };
        Page::ALL[(self.index() + step) % count]
    }"""
    new_cycle = """    pub const fn cycle(self, back: bool) -> Page {
        let count = Page::History.index() + 1;
        let step = if back { count - 1 } else { 1 };
        Page::ALL[(self.index() + step) % count]
    }"""
    replace_exact(
        page_rs,
        """        assert_eq!(Page::About.cycle(false), Page::Processes);
        assert_eq!(Page::Processes.cycle(true), Page::About);
        for page in Page::ALL {""",
        """        assert_eq!(Page::History.cycle(false), Page::Processes);
        assert_eq!(Page::Processes.cycle(true), Page::History);
        for page in Page::ALL.into_iter().filter(|page| page.opens_at_start()) {""",
        "cycle tests for live pages",
    )
    replace_exact(
        frontend,
        "        assert_eq!(PAGES.map(|(page, _)| page), Page::ALL);",
        """        assert_eq!(PAGES.last().unwrap().0, Page::Settings);
        assert_eq!(&PAGES.map(|(page, _)| page)[..6], &Page::ALL[..6]);""",
        "navigation test",
    )
    replace_exact(
        frontend,
        "        crate::memory_report::page(page);",
        """        let page = if page.opens_at_start() || page == Page::Settings { page } else { Page::Processes };
        crate::memory_report::page(page);""",
        "startup navigation",
    )
    replace_exact(page_rs, old_cycle, new_cycle, "Page::cycle")

    # 3. Allow Page::Settings inside Orbit Task Manager; block retired Components & About; keep open_orbit_settings() helper.
    backend = root / "src-gpui" / "src" / "frontend" / "backend.rs"
    replace_exact(
        backend,
        """            FrontendAction::Page(page) | FrontendAction::PageInPlace(page) => {
                self.process.details_hold = None;""",
        """            FrontendAction::Page(page) | FrontendAction::PageInPlace(page) => {
                if matches!(page, Page::Components | Page::About) {
                    return;
                }
                self.process.details_hold = None;""",
        "backend Page filter",
    )
    replace_exact(
        backend,
        "    pub(in crate::frontend) fn act(",
        """    pub(in crate::frontend) fn open_orbit_settings(&mut self) {
        let started = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent()?.parent().map(|r| r.join("smooth.exe")))
            .filter(|p| p.is_file())
            .and_then(|smooth| std::process::Command::new(smooth)
                .args(["--settings", "taskmgr"]).spawn().ok());
        if let Some(child) = started {
            #[cfg(windows)]
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id());
            }
        } else {
            self.notify_toast(widgets::ToastKind::Error, label("shell.orbitMissing"));
        }
    }

    pub(in crate::frontend) fn act(""",
        "backend open_orbit_settings helper",
    )

    # 4. Keep self.settings_view(window, cx), drop Components & About views.
    pages_rs = root / "src-gpui" / "src" / "frontend" / "pages.rs"
    replace_exact(
        pages_rs,
        """            Page::Components => self.components_view(window, cx),
            Page::Settings => self.settings_view(window, cx),
            Page::About => self.about_view(window, cx),""",
        """            Page::Settings => self.settings_view(window, cx),
            Page::Components | Page::About => div().into_any_element(),""",
        "drop Components & About views",
    )

    # 5. Strip unwanted sections & cards from settings/mod.rs (keep useful Task Manager settings + rules!).
    smod = root / "src-gpui" / "src" / "frontend" / "pages" / "settings" / "mod.rs"
    replace_exact(
        smod,
        """pub(super) const SECTIONS: [&str; 10] = [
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
];""",
        """pub(super) const SECTIONS: [&str; 7] = [
    "language",
    "startup",
    "privilege",
    "motion",
    "data",
    "rules",
    "transfer",
];""",
        "settings SECTIONS trimmed",
    )
    replace_exact(smod, "                cards.push(self.plugins_setting(cx));\n", "", "drop language plugins store")
    replace_exact(
        smod,
        """                let autostart = self.setting_toggle(
                    "autostart",
                    "settings.startup.autostart.title",
                    self.held.settings.autostart,
                    |enabled| crate::app_command::AppCommand::SetAutostart { enabled },
                    window,
                    cx,
                );
                if self.portable() {
                    let title = label("settings.startup.autostart.title");
                    let desc = label("settings.startup.autostart.desc");
                    let note = label("settings.startup.autostart.portableNote");
                    let p = self.nav.palette;
                    cards.push(SectionCard::new(
                        self.setting(
                            "autostart",
                            self.glyph("PowerIcon"),
                            title.clone(),
                            Some(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(desc.clone())
                                    .child(
                                        div()
                                            .text_size(theme::font(12.))
                                            .text_color(p.muted)
                                            .child(note.clone()),
                                    )
                                    .into_any_element(),
                            ),
                            None,
                            vec![autostart],
                        ),
                        [title, desc, note],
                    ));
                } else {
                    cards.push(self.setting_text(
                        "autostart",
                        "PowerIcon",
                        "settings.startup.autostart.title",
                        "settings.startup.autostart.desc",
                        vec![autostart],
                    ));
                }
                cards.push(self.start_page_setting(cx));
                // The tray's settings are on the Components page.
                cards.push(self.components_link(cx));""",
        """                cards.push(self.start_page_setting(cx));
                let orbit_btn = self
                    .btn("open-orbit-settings", "Smooth Orbit", None, Tone::Plain)
                    .on_click(cx.listener(|this, _, _, _| this.open_orbit_settings()))
                    .into_any_element();
                let ot = label("shell.orbitSettings");
                let od = label("shell.orbitSettingsDesc");
                cards.push(SectionCard::new(
                    self.setting(
                        "orbitSettings",
                        self.glyph("SettingsIcon"),
                        ot.clone(),
                        Some(od.clone().into_any_element()),
                        None,
                        vec![orbit_btn],
                    ),
                    [ot, od],
                ));""",
        "startup section drop autostart & components, add Smooth Orbit button",
    )
    replace_exact(
        smod,
        """                cards.push(self.task_manager_card(cx));
                if self.portable() {
                    cards.push(self.portable_cleanup_card(cx));
                }""",
        "                // Ctrl+Shift+Esc replacement and cleanup belong to Smooth Orbit.",
        "privilege section drop task_manager_card & portable_cleanup_card",
    )
    replace_exact(
        smod,
        """        // The tray's settings are on the Components page, in its first section.
        if section == "components" {
            self.open_components("tray", window, cx);
        } else {
            self.set_settings_section(section, window, cx);
        }""",
        """        if section == "components" || section == "hotkey" || section == "ai" || section == "update" {
            self.open_orbit_settings();
            return;
        }
        self.set_settings_section(section, window, cx);""",
        "locate_setting filter retired sections",
    )

    comp = root / "src-gpui" / "src" / "frontend" / "pages" / "components.rs"
    replace_exact(
        comp,
        """    pub(in crate::frontend) fn open_components(
        &mut self,
        section: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_section_search("components", window, cx);
        self.nav.located = None;
        if let Some(index) = SECTIONS.iter().position(|key| *key == section) {
            self.nav.components_rail.open_at(index);
        }
        if self.nav.page != Page::Components {
            self.act(FrontendAction::Page(Page::Components), window, cx);
        }
        cx.notify();
    }""",
        """    pub(in crate::frontend) fn open_components(
        &mut self,
        _section: &str,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.open_orbit_settings();
    }""",
        "open_components redirect",
    )

    # Disable legacy dialogs
    dialogs = frontend.with_suffix("") / "dialogs.rs"
    replace_exact(
        dialogs,
        '        if self.held.settings.unread && matches!(kind, "onboarding" | "whatsnew") {',
        """        if matches!(kind, "whatsnew" | "onboarding" | "update" | "proxy" | "hotkey") {
            return;
        }
        if self.held.settings.unread && matches!(kind, "onboarding" | "whatsnew") {""",
        "disable legacy dialogs",
    )

    # Hide taskManagerFade preference card since OS Task Manager fade/replacement is owned by Smooth Orbit.
    replace_exact(
        smod,
        """                cards.push(
                    self.setting_text(
                        "taskManagerFade",
                        "KeyboardIcon",
                        "settings.motion.taskManager.title",
                        "settings.motion.taskManager.desc",
                        vec![task_manager_fade],
                    )
                    .folded("taskManagerFade", crate::window_motion::enabled()),
                );""",
        "                let _ = task_manager_fade;",
        "hide taskManagerFade card",
    )


def patch_layout_and_clutter(root: Path) -> None:
    layout = root / "src-gpui" / "src" / "frontend" / "layout.rs"
    replace_exact(layout, "            if *page == Page::Components {", "            if *page == Page::Settings {", "sidebar bottom spacer")
    remove_block(layout, "        let update_waiting = self.held.updates", "        let marker_width = theme::dimension")
    replace_exact(layout, "            let has_dot = page == Page::Settings && update_waiting;", "            let has_dot = false;", "nav update dot")
    remove_block(layout, "/// The share of an update received", "#[cfg(test)]\nmod navigation_marker_tests")
    replace_exact(layout, "use crate::updater::{UpdatePhase, UpdateStatus};\n", "", "drop legacy badge imports")
    remove_block(layout, "    /// The update state the toolbar", "    /// Minimum search box width")
    remove_block(layout, "        let version = match self.update_button()", "        let privilege = if self.held.info.elevated")
    replace_exact(layout, "            .child(version)\n", "", "status version")
    remove_block(layout, "        let lead = match self.update_button()", "        // The border; the reading's insets")
    replace_exact(layout, "20. * 3.) + lead + refresh", "20. * 2.) + refresh", "status width")
    replace_exact(layout, "4. * 3.) + lead + compact_refresh", "4. * 2.) + compact_refresh", "compact status width")
    remove_block(layout, "    /// The version in the status bar", "    /// The refresh control's reading")
    remove_block(layout, "    /// The version, a test build's commit", "    /// Sampling in the status bar")

    front = layout.parent
    welcome = front / "welcome.rs"
    remove_block(welcome, "        if welcome {\n            self.show_welcome", "        if self.overlay.recovery_checked || self.overlay.modal.is_some()")
    remove_block(welcome, "    fn show_welcome(", "    /// Says once, when the window is first in view")

    portable = front / "portable.rs"
    original = portable.read_text(encoding="utf-8")
    if original.count("fn show_portable_notice(") != 1:
        raise SystemExit("Portable notice changed upstream")
    replace_exact(
        portable,
        original,
        """use super::Desktop;

impl Desktop {
    pub(in crate::frontend) fn portable(&self) -> bool {
        self.held.info.portable
    }
    pub(in crate::frontend) fn mark_portable_noticed(&mut self) {}
}
""",
        "portable capability only",
    )
    remove_block(front / "test_control" / "data.rs", "        // The star request, whatever the day", '        if self.options.fixture.is_some() && control["updateNotice"]')

    hints = front / "hardware_support.rs"
    remove_block(hints, "        let link = gaps.iter().any(SupportGap::reportable)", "        Some(\n            div()\n                .flex()\n                .flex_col()\n                .gap(px(4.))")
    remove_block(hints, "                .children(link.map(|link| {", "                .into_any_element(),\n        )\n    }\n\n    fn reading_button")

    dispatch = front.parent / "commands" / "dispatch.rs"
    remove_block(dispatch, "        AppCommand::CheckUpdate =>", "        AppCommand::OpenSensorDriverPage =>")
    remove_block(dispatch, "        AppCommand::OpenHomepage =>", "        AppCommand::OpenLogDir =>")
    replace_exact(
        dispatch,
        "        AppCommand::OpenLogDir =>",
        """        AppCommand::CheckUpdate | AppCommand::InstallUpdate | AppCommand::SetUpdateSettings { .. }
        | AppCommand::OpenReleasePage { .. } | AppCommand::OpenHomepage | AppCommand::OpenRepository
        | AppCommand::OpenDownloadPage | AppCommand::OpenProjectPage { .. }
        | AppCommand::OpenHardwareIssue { .. } | AppCommand::OpenHelp { .. }
        | AppCommand::OpenLatestRelease | AppCommand::OpenCommunity | AppCommand::OpenChannel
            => Ok(AppReply::Unit),
        AppCommand::OpenLogDir =>""",
        "disable upstream links and manual updater",
    )

    lib = root / "src-gpui" / "src" / "lib.rs"
    replace_exact(
        lib,
        """    if update_worker {
        updater::start(&host);
    }""",
        "    let _ = update_worker; // Orbit owns updates",
        "disable updater worker",
    )
    replace_exact(
        lib,
        "        updater::run_mode,\n        update_check::run_mode,\n",
        "",
        "legacy updater CLI",
    )


def patch_settings_and_hot_reload(root: Path) -> None:
    settings_rs = root / "crates" / "argus-app" / "src" / "settings.rs"
    replace_exact(
        settings_rs,
        "    pub theme: Theme,\n",
        """    pub theme: Theme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,\n""",
        "Settings.accent_color field",
    )
    text = settings_rs.read_text(encoding="utf-8")
    marker = "impl Default for Settings {"
    idx = text.find(marker)
    if idx < 0:
        raise SystemExit(f"[patch_orbit_taskmgr] Missing {marker} in {settings_rs}")
    head, tail = text[:idx], text[idx:]
    replacements = [
        ("theme: Theme::default(),", "theme: Theme::default(),\n            accent_color: None,"),
        ("onboarding: 0,", "onboarding: 99,"),
        ('seen_version: String::new(),', 'seen_version: "0.10.1".into(),'),
        ("close_to_tray: true,", "close_to_tray: false,"),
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

    # Lock only duplicate/stripped features on load; preserve useful process rules!
    replace_exact(
        settings_rs,
        "    pub(super) fn migrate(&mut self) {",
        """    pub(super) fn migrate(&mut self) {
        self.ai_access = false;
        self.update_check = false;
        self.update_notify = false;
        self.whats_new = false;
        self.onboarding = 99;
        self.seen_version = "0.10.1".into();
        self.tray_visible = false;
        self.tray_card = false;
        self.hotkey_enabled = false;
        self.desktop_monitor.enabled = false;
        self.taskbar_monitor.enabled = false;""",
        "lock duplicate features on load",
    )

    store = settings_rs.with_suffix("") / "store.rs"
    replace_exact(
        store,
        "    retired: AtomicBool,\n}",
        "    retired: AtomicBool,\n    last_stamp: Mutex<Option<(std::time::SystemTime, u64)>>,\n}",
        "SettingsStore.last_stamp field",
    )
    replace_exact(
        store,
        "            retired: AtomicBool::new(false),",
        """            retired: AtomicBool::new(false),
            last_stamp: Mutex::new(None),""",
        "SettingsStore.last_stamp init",
    )
    replace_exact(
        store,
        """    pub fn get(&self) -> Settings {
        self.current.lock().unwrap().settings.clone()
    }""",
        """    pub fn get(&self) -> Settings {
        self.current.lock().unwrap().settings.clone()
    }

    pub fn reload_if_changed(&self) -> Option<(Settings, Settings)> {
        let written = self.saving.try_lock().ok()?;
        if self.unread() || self.retired.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        let meta = std::fs::metadata(&self.path).ok()?;
        let stamp = (meta.modified().ok()?, meta.len());
        {
            let last = self.last_stamp.lock().unwrap();
            if *last == Some(stamp) {
                return None;
            }
        }
        let bytes = std::fs::read(&self.path).ok()?;
        let mut next: Settings = serde_json::from_slice(&bytes).ok()?;
        next.migrate();
        let mut current = self.current.lock().unwrap();
        if current.revision != *written {
            return None;
        }
        *self.last_stamp.lock().unwrap() = Some(stamp);
        let prev = current.settings.clone();
        current.settings = next.clone();
        Some((prev, next))
    }""",
        "SettingsStore::reload_if_changed",
    )

    theme = root / "src-gpui" / "src" / "frontend" / "theme.rs"
    replace_exact(
        theme,
        "use std::collections::HashMap;\n",
        """use std::collections::HashMap;
use std::sync::Mutex;

static ACCENT_OVERRIDE: Mutex<Option<String>> = Mutex::new(None);

pub(in crate::frontend) fn set_accent_override(hex: Option<String>) {
    let valid = hex.and_then(|s| {
        let h = s.trim().trim_start_matches('#');
        (h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| format!("#{}", h.to_ascii_lowercase()))
    });
    *ACCENT_OVERRIDE.lock().unwrap() = valid;
}

fn accent_override() -> Option<String> {
    ACCENT_OVERRIDE.lock().unwrap().clone()
}
""",
        "theme.rs ACCENT_OVERRIDE",
    )
    replace_exact(
        theme,
        """    tokens.colors.primary = color("accent");
    if let Some(accent) = argus_core::theme::accent_colors() {
        tokens.colors.primary = parse_color(if mode == ThemeMode::Dark {
            &accent.light2
        } else {
            &accent.dark1
        });
    }
    tokens.colors.primary_foreground = color("on-accent");""",
        """    tokens.colors.primary = color("accent");
    tokens.colors.primary_foreground = color("on-accent");
    if let Some(custom) = accent_override() {
        let c = parse_color(&custom);
        tokens.colors.primary = c;
        let rgba = Rgba::from(c);
        let lum = 0.2126 * rgba.r + 0.7152 * rgba.g + 0.0722 * rgba.b;
        tokens.colors.primary_foreground = if lum > 0.56 {
            parse_color("#141414")
        } else {
            parse_color("#ffffff")
        };
    } else if let Some(accent) = argus_core::theme::accent_colors() {
        tokens.colors.primary = parse_color(if mode == ThemeMode::Dark {
            &accent.light2
        } else {
            &accent.dark1
        });
    }""",
        "theme.rs apply accent override",
    )
    replace_exact(
        theme,
        '    tokens.colors.ring = color("accent");',
        "    tokens.colors.ring = tokens.colors.primary;",
        "theme.rs ring color follows primary",
    )

    toasts = root / "src-gpui" / "src" / "frontend" / "dialogs" / "toasts.rs"
    replace_exact(
        toasts,
        """        if self.nav.ticks.is_multiple_of(4) {
            self.announce_update(window, cx);
            changed |= self.announce_portable();
            changed |= self.announce_star();
        }""",
        """        if self.nav.ticks.is_multiple_of(4) {
            if !self.options.test
                && let Some((prev, next)) = self.host.settings().reload_if_changed()
            {
                if prev.accent_color != next.accent_color {
                    theme::set_accent_override(next.accent_color.clone());
                }
                if prev.theme != next.theme || prev.accent_color != next.accent_color {
                    crate::shell::apply_theme(&self.host, next.theme);
                }
                if prev.language != next.language {
                    crate::catalog::set_locale(next.language.resolve());
                    crate::shell::apply_language(&self.host);
                }
                if prev.history != next.history {
                    let dir = self.host.history_dir();
                    let path = dir.read().clone();
                    self.host.app().sampler.send(argus_app::sampler::Control::SetHistoryDir(
                        (next.history && dir.recording_allowed).then_some(path),
                    ));
                }
                if prev.minimized_interval != next.minimized_interval
                    || prev.tray_interval != next.tray_interval
                {
                    self.host.app().sampler.send(next.background_intervals());
                }
                if prev.tray_visible != next.tray_visible
                    || prev.tray_icon != next.tray_icon
                    || prev.tray_metric != next.tray_metric
                    || prev.tray_card != next.tray_card
                {
                    crate::shell::apply_tray(&next);
                }
                if prev.hardware_acceleration != next.hardware_acceleration {
                    crate::settings::apply_graphics_settings(&next);
                }
                self.held.settings.settings = next;
                changed = true;
            }
        }""",
        "toasts.rs strip nags and add 1s hot-reload",
    )


def patch_rebrand(root: Path) -> None:
    config = root / "crates" / "argus-app" / "src" / "config.rs"
    replace_exact(
        config,
        "        product_name().into()",
        """        if argus_core::i18n::locale() == argus_core::i18n::Locale::RuRu {
            "Диспетчер задач Orbit".into()
        } else {
            product_name().into()
        }""",
        "localized Orbit title",
    )
    tray = root / "src-gpui" / "src" / "frontend" / "tray.rs"
    replace_exact(
        tray,
        '.child(div().font_weight(FontWeight::SEMIBOLD).child("Argus"))',
        '.child(div().font_weight(FontWeight::SEMIBOLD).child(argus_app::config::app_title()))',
        "tray.rs header brand",
    )
    replace_exact(tray, '.child("Argus"),', '.child(argus_app::config::app_title()),', "tray.rs card brand")

    export = root / "src-gpui" / "src" / "frontend" / "tables" / "export.rs"
    replace_exact(
        export,
        '"Argus-{name}-{}_{:02}-{:02}-{:02}-{count}.csv",',
        '"OrbitTaskManager-{name}-{}_{:02}-{:02}-{:02}-{count}.csv",',
        "export csv filename",
    )

    win = root / "src-gpui" / "src" / "platform" / "windows.rs"
    replace_exact(win, '"cannot start Argus in a non-interactive Windows session (session {id});', '"cannot start Orbit Task Manager in a non-interactive Windows session (session {id});', "windows.rs non-interactive 1")
    replace_exact(win, '"cannot start Argus in a non-interactive Windows session; launch', '"cannot start Orbit Task Manager in a non-interactive Windows session; launch', "windows.rs non-interactive 2")

    hrep = root / "crates" / "argus-view-logic" / "src" / "hardware_report.rs"
    replace_exact(hrep, '"**Argus hardware support report**"', '"**Orbit Task Manager hardware support report**"', "hardware_report heading")
    replace_exact(hrep, '"- Argus: {} (service: {})"', '"- Orbit Task Manager: {} (service: {})"', "hardware_report line")

    hdir = root / "crates" / "argus-core" / "src" / "history" / "directory.rs"
    replace_exact(hdir, 'dir.join("Argus History")', 'dir.join("Orbit Task Manager History")', "history directory name")

    locales = root / "locales"
    changed_files = 0
    for jf in sorted(locales.rglob("*.json")):
        data = json.loads(jf.read_text(encoding="utf-8"))
        patched = patch_json_values(data)
        if jf.name == "processes.json":
            featured = patched["featured"]
            for field in ("description", "entryHint"):
                featured[field] = (
                    featured[field]
                    .replace("argus-helper.exe", "OrbitFiles.exe")
                    .replace("argus.exe", "OrbitTaskManager.exe")
                    .replace("argus", "orbit")
                )
        if jf.name == "shell.json" and isinstance(patched, dict):
            if jf.parent.name == "ru-RU":
                patched["page"]["settings"] = "Настройки"
                patched["orbitSettings"] = "Общие настройки Smooth Orbit"
                patched["orbitSettingsDesc"] = "Тема, акцент, Ctrl+Shift+Esc и параметры панели"
                patched["orbitMissing"] = "Не удалось открыть настройки. Проверь установку Smooth Orbit."
            elif jf.parent.name == "en-US":
                patched["page"]["settings"] = "Settings"
                patched["orbitSettings"] = "Smooth Orbit settings"
                patched["orbitSettingsDesc"] = "Theme, accent, Ctrl+Shift+Esc and bar options"
                patched["orbitMissing"] = "Cannot open settings. Check the Smooth Orbit installation."
            else:
                patched["orbitSettings"] = "Smooth Orbit settings"
                patched["orbitSettingsDesc"] = "Theme, accent, Ctrl+Shift+Esc and bar options"
                patched["orbitMissing"] = "Cannot open settings. Check the Smooth Orbit installation."
        if patched != data:
            jf.write_text(json.dumps(patched, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
            changed_files += 1
    print(f"[patch_orbit_taskmgr] Rebranded {changed_files} locale JSON files.")


def verify_integration(root: Path) -> None:
    leaks = []
    for lang in ("ru-RU", "en-US"):
        for jf in sorted((root / "locales" / lang).rglob("*.json")):
            data = json.loads(jf.read_text(encoding="utf-8"))
            def walk(obj, path=""):
                if isinstance(obj, str):
                    cleaned = PROTECT_RE.sub("", obj)
                    if re.search(r"\bargus\b", cleaned, flags=re.IGNORECASE):
                        leaks.append(f"{lang}/{jf.name}:{path}: {obj[:80]}")
                elif isinstance(obj, dict):
                    for k, v in obj.items():
                        walk(v, f"{path}.{k}")
                elif isinstance(obj, list):
                    for idx, v in enumerate(obj):
                        walk(v, f"{path}[{idx}]")
            walk(data)
    if leaks:
        raise SystemExit("[patch_orbit_taskmgr] Brand leaks remain:\n" + "\n".join(leaks[:20]))
    print("[patch_orbit_taskmgr] Verified 0 user-visible brand leaks in ru-RU & en-US locales.")


def patch_uipi_hotkey_bridge(root: Path) -> None:
    """Install an elevated-only low-level keyboard bridge inside Orbit Task Manager
    so Win+E, Win, Win+V, Win+A, Alt+Tab, etc. keep routing to Smooth Orbit even
    when an elevated window has focus (UIPI blocks Medium smooth.exe's hook)."""
    src = Path(__file__).resolve().parent / "orbit_uipi_keys.rs"
    dst = root / "src-gpui" / "src" / "frontend" / "orbit_uipi_keys.rs"
    dst.write_text(src.read_text(encoding="utf-8"), encoding="utf-8")
    frontend = root / "src-gpui" / "src" / "frontend.rs"
    replace_exact(
        frontend,
        "const PAGES: [(Page, &str); 7] = [",
        "mod orbit_uipi_keys;\n\nconst PAGES: [(Page, &str); 7] = [",
        "declare orbit_uipi_keys module",
    )
    replace_exact(
        frontend,
        "                theme::set_accent_override(saved.accent_color.clone());",
        "                orbit_uipi_keys::start_if_elevated();\n                theme::set_accent_override(saved.accent_color.clone());",
        "start elevated UIPI hotkey bridge",
    )
    print("[patch_orbit_taskmgr] Installed elevated UIPI hotkey bridge.")


def main() -> int:
    if len(sys.argv) != 2:
        raise SystemExit("Usage: patch_orbit_taskmgr.py <argus-src-root>")
    root = Path(sys.argv[1]).resolve()
    for rel in (
        "resources/app.json",
        "src-gpui/src/frontend.rs",
        "src-gpui/src/frontend/backend.rs",
        "src-gpui/src/frontend/layout.rs",
        "src-gpui/src/frontend/pages/settings/mod.rs",
        "src-gpui/src/frontend/dialogs/toasts.rs",
        "src-gpui/src/frontend/theme.rs",
        "crates/argus-app/src/settings.rs",
        "crates/argus-app/src/settings/store.rs",
    ):
        if not (root / rel).is_file():
            raise SystemExit(f"[patch_orbit_taskmgr] Missing expected file: {rel}")

    patch_manifest(root)
    patch_settings_and_pages(root)
    patch_layout_and_clutter(root)
    patch_settings_and_hot_reload(root)
    patch_uipi_hotkey_bridge(root)
    patch_rebrand(root)
    verify_integration(root)

    res = Path(__file__).resolve().parents[1] / "crates/shell/res"
    resource = root / "build-support/app-resource.rs"
    replace_exact(resource, "let version = program.version;", 'let version = if program.bin == "argus" { "1.8.0" } else { program.version };', "Orbit file version")
    replace_exact(resource, "quote(&icon.display().to_string())", r'icon.display().to_string().trim_start_matches(r"\\?\").replace(char::from(92), "/")', "portable RC path")
    icons = root / "resources/icons"
    (icons / "icon.ico").write_bytes((res / "orbit-taskmgr.ico").read_bytes())
    svg = (res / "orbit-taskmgr.svg").read_text(encoding="utf-8")
    for logo in [root / "resources/logo.svg", *icons.glob("logo-*.svg")]:
        logo.write_text(svg, encoding="utf-8")

    # Isolate privileged runtime namespace from standalone upstream Argus so Orbit Task Manager
    # never collides with legacy `C:\Program Files\Argus Privileged` or `ArgusPrivileged` service.
    replace_exact(
        root / "crates/argus-service/src/install.rs",
        'self.0.join("Argus Privileged")',
        'self.0.join("Orbit Task Manager Privileged")',
        "argus-service install dir",
    )
    replace_exact(
        root / "crates/argus-service/src/layout.rs",
        '"Argus Privileged Dev"',
        '"Orbit Task Manager Privileged Dev"',
        "argus-service layout dev dir",
    )
    replace_exact(
        root / "crates/argus-service/src/layout.rs",
        '"Argus Privileged"',
        '"Orbit Task Manager Privileged"',
        "argus-service layout dir",
    )
    lib_svc = root / "crates/argus-service/src/lib.rs"
    replace_exact(
        lib_svc,
        'name.eq_ignore_ascii_case("ArgusPrivileged") || name.eq_ignore_ascii_case("ArgusPrivilegedDev")',
        'name.eq_ignore_ascii_case("OrbitTaskManagerPrivileged") || name.eq_ignore_ascii_case("OrbitTaskManagerPrivilegedDev")',
        "service reserved check",
    )
    replace_exact(lib_svc, '"ArgusPrivilegedDev"', '"OrbitTaskManagerPrivilegedDev"', "service dev name")
    replace_exact(lib_svc, '"ArgusPrivileged"', '"OrbitTaskManagerPrivileged"', "service name")
    replace_exact(
        lib_svc,
        r'r"\\.\pipe\Argus.Privileged.Dev.v1"',
        r'r"\\.\pipe\Orbit.TaskManager.Privileged.Dev.v1"',
        "pipe dev name",
    )
    replace_exact(
        lib_svc,
        r'r"\\.\pipe\Argus.Privileged.v1"',
        r'r"\\.\pipe\Orbit.TaskManager.Privileged.v1"',
        "pipe name",
    )
    replace_all_svc = root / "crates/argus-service/src/protocol.rs"
    txt_proto = replace_all_svc.read_text(encoding="utf-8")
    txt_proto = txt_proto.replace('"ArgusPrivileged"', '"OrbitTaskManagerPrivileged"')
    txt_proto = txt_proto.replace('"argusprivilegeddev"', '"orbittaskmanagerprivilegeddev"')
    txt_proto = txt_proto.replace('"argusprivilegedDEV"', '"orbittaskmanagerprivilegedDEV"')
    replace_all_svc.write_text(txt_proto, encoding="utf-8")
    replace_exact(
        root / "crates/argus-service/src/admin/task.rs",
        'format!("Argus.{id}.{sid}")',
        'format!("OrbitTaskManager.{id}.{sid}")',
        "admin task name",
    )
    replace_exact(
        root / "crates/argus-service/src/admin/task.rs",
        'let sid = name.strip_prefix(&format!("Argus.{id}."))?;',
        'let sid = name.strip_prefix(&format!("OrbitTaskManager.{id}."))?;',
        "admin task owner prefix",
    )
    replace_exact(
        root / "crates/argus-service/src/admin/commit.rs",
        'if self.id == "dev.argus.taskmanager" {',
        'if self.id == "dev.smoothorbit.taskmanager" {',
        "admin commit id",
    )
    replace_exact(
        root / "crates/argus-service/src/admin/links.rs",
        'if id != "dev.argus.taskmanager" || !crate::taskmgr::is_interface_copy(current) {',
        'if id != "dev.smoothorbit.taskmanager" || !crate::taskmgr::is_interface_copy(current) {',
        "admin links id 1",
    )
    replace_exact(
        root / "crates/argus-service/src/admin/links.rs",
        '|| (targets.id == "dev.argus.taskmanager" && crate::taskmgr::is_interface_copy(target)))',
        '|| (targets.id == "dev.smoothorbit.taskmanager" && crate::taskmgr::is_interface_copy(target)))',
        "admin links id 2",
    )
    replace_exact(
        root / "crates/argus-service/src/taskmgr/entrypoints.rs",
        '"dev.argus.taskmanager"',
        '"dev.smoothorbit.taskmanager"',
        "taskmgr entrypoints id",
    )
    # Bump workspace & Cargo.lock crate versions to 1.7.0 so env!("CARGO_PKG_VERSION"), seenVersion,
    # and binary metadata all report 1.7.0 cleanly under --locked builds.
    ws_toml = root / "Cargo.toml"
    replace_exact(ws_toml, 'version = "0.10.1"', 'version = "1.8.0"', "workspace version 1.8.0")
    lock_path = root / "Cargo.lock"
    if lock_path.is_file():
        lock_txt = lock_path.read_text(encoding="utf-8")
        for pkg in ("argus", "argus-app", "argus-core", "argus-service", "argus-update-signature", "argus-gpui", "argus-view-logic", "argus-plugin", "argus-fuzz", "argus-window-probe", "argus-update-signer", "argus-plugin-cli"):
            lock_txt = lock_txt.replace(
                f'name = "{pkg}"\nversion = "0.10.1"',
                f'name = "{pkg}"\nversion = "1.8.0"',
            )
        lock_path.write_text(lock_txt, encoding="utf-8")
    for rel, old, new in (
        ("crates/argus-app/src/plugins/package.rs", 'concat!("Argus/", env!("CARGO_PKG_VERSION"))', 'concat!("OrbitTaskManager/", env!("CARGO_PKG_VERSION"))'),
        ("src-gpui/src/mcp.rs", '"name": "argus"', '"name": "orbit-taskmgr"'),
    ):
        p = root / rel
        if p.is_file():
            t = p.read_text(encoding="utf-8")
            if old in t:
                p.write_text(t.replace(old, new), encoding="utf-8")
    print("[patch_orbit_taskmgr] Applied deep Orbit Task Manager 1.7.0 patches successfully.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
