#!/usr/bin/env python3
"""Deep Orbit Task Manager integration patch for Argus v0.10.1 (AGPL-3.0).

- Redirects every Settings / Components / About entry point and `Ctrl+,` to Smooth Orbit (`../smooth.exe --settings taskmgr`).
- Hides duplicate Components & About pages, Process rules menu entry, update badge, What's New dialog,
  background updater worker, and portable/star nag toasts.
- Rebrands manifest, hardcoded UI/export/error strings, and all localization JSON string values
  to Orbit Task Manager (preserving JSON keys and internal `Argus Privileged` / `argus-taskmgr-*` identifiers).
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
    out = re.sub(r"\bArgus\b", "Orbit Task Manager", out, flags=re.ASCII)
    for i, orig in enumerate(stashed):
        out = out.replace(f"\x00A{i}\x00", orig)
    return out


def patch_json_values(obj):
    if isinstance(obj, str):
        return rebrand_value(obj)
    if isinstance(obj, list):
        return [patch_json_values(v) for v in obj]
    if isinstance(obj, dict):
        # NEVER rename JSON keys (e.g. "ArgusFace", "updateArgus")!
        return {k: patch_json_values(v) for k, v in obj.items()}
    return obj


def patch_manifest(root: Path) -> None:
    manifest_path = root / "resources" / "app.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    data["productName"] = "Orbit Task Manager"
    data["identifier"] = "dev.smoothorbit.taskmanager"
    data["publisher"] = "Smooth Orbit"
    # Retain upstream authorship and license notices.
    data["homepage"] = "https://github.com/NuLevka/Smooth-Orbit"
    data["community"] = {}
    manifest_path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def patch_settings_redirect_and_pages(root: Path) -> None:
    # 1. Shrink PAGES from 9 -> 7 (drop Components and About, keep Settings as redirect button).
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

    # Initialize accent override before first theme::apply.
    replace_exact(
        frontend,
        "                let saved = host.settings().get();\n                theme::apply(",
        "                let saved = host.settings().get();\n                theme::set_accent_override(saved.accent_color.clone());\n                theme::apply(",
        "frontend initial accent override",
    )

    # 2. Restrict Ctrl+Tab cycling to the 6 live data pages.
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
    replace_exact(page_rs, """        assert_eq!(Page::About.cycle(false), Page::Processes);
        assert_eq!(Page::Processes.cycle(true), Page::About);
        for page in Page::ALL {""", """        assert_eq!(Page::History.cycle(false), Page::Processes);
        assert_eq!(Page::Processes.cycle(true), Page::History);
        for page in Page::ALL.into_iter().filter(|page| page.opens_at_start()) {""",
        "cycle tests for live pages")
    replace_exact(frontend, "        assert_eq!(PAGES.map(|(page, _)| page), Page::ALL);",
        """        assert_eq!(PAGES.last().unwrap().0, Page::Settings);
        assert_eq!(&PAGES.map(|(page, _)| page)[..6], &Page::ALL[..6]);""",
        "navigation test")
    # Reject retired pages even on startup with a saved page or an explicit --page.
    replace_exact(frontend, "        crate::memory_report::page(page);",
        """        let page = if page.opens_at_start() { page } else { Page::Processes };
        crate::memory_report::page(page);""", "startup navigation")
    replace_exact(page_rs, old_cycle, new_cycle, "Page::cycle")

    # 3. Redirect Page::Settings, Components, About, Ctrl+, in backend.rs.
    backend = root / "src-gpui" / "src" / "frontend" / "backend.rs"
    replace_exact(
        backend,
        """            FrontendAction::Page(page) | FrontendAction::PageInPlace(page) => {
                self.process.details_hold = None;""",
        """            FrontendAction::Page(page) | FrontendAction::PageInPlace(page) => {
                if page == Page::Settings {
                    self.open_orbit_settings();
                    return;
                }
                if matches!(page, Page::Components | Page::About) {
                    return;
                }
                self.process.details_hold = None;""",
        "backend Page redirect",
    )
    replace_exact(
        backend,
        """            if key == "f" {
                self.focus_page_search(window, cx);
                cx.stop_propagation();
                return;
            }""",
        """            if key == "," {
                self.open_orbit_settings();
                cx.stop_propagation();
                return;
            }
            if key == "f" {
                self.focus_page_search(window, cx);
                cx.stop_propagation();
                return;
            }""",
        "backend Ctrl+, redirect",
    )
    # Add open_orbit_settings() helper inside `impl Desktop`.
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

    # 4. Redirect internal settings/components jump helpers.
    pages_rs = root / "src-gpui" / "src" / "frontend" / "pages.rs"
    replace_exact(pages_rs,
        """            Page::Components => self.components_view(window, cx),
            Page::Settings => self.settings_view(window, cx),
            Page::About => self.about_view(window, cx),""",
        """            Page::Components | Page::Settings | Page::About => div().into_any_element(),""",
        "never render legacy settings")
    replace_exact(
        pages_rs,
        """    pub(in crate::frontend) fn set_settings_section(
        &mut self,
        section: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_section_search("settings", window, cx);
        self.nav.located = None;
        if let Some(index) = settings::SECTIONS.iter().position(|s| *s == section) {
            self.nav.settings_rail.open_at(index);
        }
        if self.nav.page != Page::Settings {
            self.act(FrontendAction::Page(Page::Settings), window, cx);
        }""",
        """    pub(in crate::frontend) fn set_settings_section(
        &mut self,
        _section: &str,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.open_orbit_settings();""",
        "set_settings_section clean body",
    )

    smod = root / "src-gpui" / "src" / "frontend" / "pages" / "settings" / "mod.rs"
    replace_exact(
        smod,
        """        // The tray's settings are on the Components page, in its first section.
        if section == "components" {
            self.open_components("tray", window, cx);
        } else {
            self.set_settings_section(section, window, cx);
        }
        self.nav.located = Some(Located::new(item));""",
        """        let _ = (section, item);
        self.open_orbit_settings();""",
        "locate_setting redirect",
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

    menus = frontend.with_suffix("") / "menus.rs"
    replace_exact(menus, """        advanced.push(
            MenuItem::new(
                label("processes.menu.addRule"),
                FrontendAction::Dialog("ruleScope".into(), json!({"name": primary.name})),
            )
            .icon("AddRuleIcon"),
        );\n""", "", "remove process-specific rules menu")
    replace_exact(menus, "            advanced.push(MenuItem::separator());",
        """            if !advanced.is_empty() {
                advanced.push(MenuItem::separator());
            }""", "no leading separator in process menu")
    replace_exact(menus, """        items.push(
            MenuItem::new(
                label("processes.menu.advanced"),
                FrontendAction::CloseOverlay,
            )
            .icon("AdvancedIcon")
            .submenu(advanced),
        );""", """        if !advanced.is_empty() {
            items.push(
                MenuItem::new(
                    label("processes.menu.advanced"),
                    FrontendAction::CloseOverlay,
                )
                .icon("AdvancedIcon")
                .submenu(advanced),
            );
        }""", "no empty submenu for grouped processes")
    dialogs = frontend.with_suffix("") / "dialogs.rs"
    replace_exact(dialogs, '        if self.held.settings.unread && matches!(kind, "onboarding" | "whatsnew") {',
        """        if matches!(kind, "rule" | "ruleScope" | "whatsnew" | "onboarding" | "update" | "proxy" | "hotkey") {
            return;
        }
        if self.held.settings.unread && matches!(kind, "onboarding" | "whatsnew") {""", "disable legacy dialogs")


def patch_layout_and_clutter(root: Path) -> None:
    layout = root / "src-gpui" / "src" / "frontend" / "layout.rs"
    replace_exact(layout, "            if *page == Page::Components {", "            if *page == Page::Settings {", "sidebar bottom spacer")
    remove_block(layout, "        let update_waiting = self.held.updates", "        let marker_width = theme::dimension")
    replace_exact(layout, "            let has_dot = page == Page::Settings && update_waiting;",
        "            let has_dot = false;", "nav update dot")
    remove_block(layout, "/// The share of an update received", "#[cfg(test)]\nmod navigation_marker_tests")
    replace_exact(layout, "use crate::updater::{UpdatePhase, UpdateStatus};\n", "", "drop legacy badge imports")
    replace_exact(
        layout,
        """            MenuItem::new(
                label("shell.more.rules"),
                FrontendAction::Dialog("rule".into(), json!({})),
            )
            .icon("RulesIcon"),\n""",
        "",
        "more menu rules item",
    )
    # Remove the version, its click targets and reserved width, including compact mode.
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
    # Keep portable status for privilege checks. No marketing notification, even via controls.
    portable = front / "portable.rs"
    original = portable.read_text(encoding="utf-8")
    if original.count("fn show_portable_notice(") != 1:
        raise SystemExit("Portable notice changed upstream")
    replace_exact(portable, original, """use super::Desktop;

impl Desktop {
    pub(in crate::frontend) fn portable(&self) -> bool {
        self.held.info.portable
    }
    pub(in crate::frontend) fn mark_portable_noticed(&mut self) {}
}
""", "portable capability only")
    remove_block(front / "test_control" / "data.rs", "        // The star request, whatever the day", '        if self.options.fixture.is_some() && control["updateNotice"]')
    # Preserve unsupported-hardware diagnostics without an upstream report link.
    hints = front / "hardware_support.rs"
    remove_block(hints, "        let link = gaps.iter().any(SupportGap::reportable)", "        Some(\n            div()\n                .flex()\n                .flex_col()\n                .gap(px(4.))")
    remove_block(hints, "                .children(link.map(|link| {", "                .into_any_element(),\n        )\n    }\n\n    fn reading_button")
    dispatch = front.parent / "commands" / "dispatch.rs"
    remove_block(dispatch, "        AppCommand::CheckUpdate =>", "        AppCommand::OpenSensorDriverPage =>")
    remove_block(dispatch, "        AppCommand::OpenHomepage =>", "        AppCommand::OpenLogDir =>")
    replace_exact(dispatch, "        AppCommand::OpenLogDir =>", """        AppCommand::CheckUpdate | AppCommand::InstallUpdate | AppCommand::SetUpdateSettings { .. }
        | AppCommand::OpenReleasePage { .. } | AppCommand::OpenHomepage | AppCommand::OpenRepository
        | AppCommand::OpenDownloadPage | AppCommand::OpenProjectPage { .. }
        | AppCommand::OpenHardwareIssue { .. } | AppCommand::OpenHelp { .. }
        | AppCommand::OpenLatestRelease | AppCommand::OpenCommunity | AppCommand::OpenChannel
            => Ok(AppReply::Unit),
        AppCommand::OpenLogDir =>""", "disable upstream links and manual updater")

    # Disable background worker and legacy update command-line modes.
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
        "        updater::run_mode,\n        update_check::run_mode,\n", "", "legacy updater CLI")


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

    # Apply the same restrictions to old profiles and subsequent reloads.
    replace_exact(settings_rs, "    pub(super) fn migrate(&mut self) {",
        """    pub(super) fn migrate(&mut self) {
        self.ai_access = false;
        self.rules.clear();
        self.update_check = false;
        self.update_notify = false;
        self.whats_new = false;
        self.onboarding = 99;
        self.seen_version = "0.10.1".into();
        self.tray_visible = false;
        self.tray_card = false;
        self.hotkey_enabled = false;
        self.desktop_monitor.enabled = false;
        self.taskbar_monitor.enabled = false;""", "lock duplicate features on load")

    store = settings_rs.with_suffix("") / "store.rs"
    replace_exact(store, "    retired: AtomicBool,\n}",
        "    retired: AtomicBool,\n    last_stamp: Mutex<Option<(std::time::SystemTime, u64)>>,\n}",
        "SettingsStore.last_stamp field")
    replace_exact(store, "            retired: AtomicBool::new(false),",
        """            retired: AtomicBool::new(false),
            last_stamp: Mutex::new(None),""", "SettingsStore.last_stamp init")
    replace_exact(
        store,
        """    pub fn get(&self) -> Settings {
        self.current.lock().unwrap().settings.clone()
    }""",
        """    pub fn get(&self) -> Settings {
        self.current.lock().unwrap().settings.clone()
    }

    /// Reloads `settings.json` when changed externally (e.g. by Smooth Orbit), returning `(prev, next)`.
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

    # Add ACCENT_OVERRIDE support in theme.rs.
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

    # Disable nag toasts + add 1s hot-reload poll in dialogs/toasts.rs.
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
    replace_exact(config, '        product_name().into()',
        """        if argus_core::i18n::locale() == argus_core::i18n::Locale::RuRu {
            "Диспетчер задач Orbit".into()
        } else {
            product_name().into()
        }""", "localized Orbit title")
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

    # Patch all locales/*/*.json string VALUES only (never JSON keys!).
    locales = root / "locales"
    changed_files = 0
    for jf in sorted(locales.rglob("*.json")):
        data = json.loads(jf.read_text(encoding="utf-8"))
        patched = patch_json_values(data)
        if jf.name == "processes.json":
            # The featured-process editor used upstream executable names as examples.
            featured = patched["featured"]
            for field in ("description", "entryHint"):
                featured[field] = featured[field].replace("argus-helper.exe", "OrbitFiles.exe").replace("argus.exe", "OrbitTaskManager.exe").replace("argus", "orbit")
            if "argus" in json.dumps(featured).lower():
                raise SystemExit(f"Legacy process examples in {jf}")
        if jf.name == "shell.json" and isinstance(patched, dict):
            if jf.parent.name == "ru-RU":
                patched["page"]["settings"] = "Настройки Orbit"
            elif jf.parent.name == "en-US":
                patched["page"]["settings"] = "Orbit settings"
            patched["orbitMissing"] = (
                "Не удалось открыть настройки. Проверь установку Smooth Orbit."
                if jf.parent.name == "ru-RU" else "Cannot open settings. Check the Smooth Orbit installation."
            )
        if patched != data:
            jf.write_text(json.dumps(patched, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
            changed_files += 1
    print(f"[patch_orbit_taskmgr] Rebranded {changed_files} locale JSON files.")


def verify_integration(root: Path) -> None:
    src = root / "src-gpui" / "src"
    front = src / "frontend"
    app = root / "crates" / "argus-app" / "src"
    def check(file: Path, forbidden=(), required=()):
        code = file.read_text(encoding="utf-8")
        for marker in forbidden:
            if marker in code:
                raise SystemExit(f"Legacy control in {file}: {marker}")
        for marker in required:
            if marker not in code:
                raise SystemExit(f"Missing Orbit integration in {file}: {marker}")

    check(src / "lib.rs", ["updater::start(", "updater::run_mode,", "update_check::run_mode,"])
    check(src / "frontend.rs", ["ComponentsIcon", "InfoIcon"], ["page.opens_at_start()", "set_accent_override("])
    check(front / "backend.rs", required=['.args(["--settings", "taskmgr"])', 'if key == ","', "if page == Page::Settings"])
    check(front / "layout.rs", ["version_badge(", "update_badge(", ".child(version)", 'open_dialog("whatsnew"', "shell.more.rules"])
    check(front / "dialogs.rs", required=['matches!(kind, "rule" | "ruleScope" | "whatsnew" | "onboarding" | "update"'])
    check(front / "menus.rs", ["processes.menu.addRule"])
    check(front / "pages.rs", ["self.components_view(", "self.settings_view(", "self.about_view("])
    check(front / "portable.rs", ["show_portable_notice", "OpenDownloadPage", "OpenLatestRelease"])
    check(front / "welcome.rs", ["self.show_welcome(", 'open_dialog("whatsnew"'])
    check(front / "dialogs" / "toasts.rs", ["announce_update(", "announce_star(", "announce_portable("], ["reload_if_changed()", "apply_theme(", "set_accent_override("])
    check(src / "commands" / "dispatch.rs", ["commands::open_repository(", "commands::open_download_page(", "commands::check_update(", "commands::install_update("])
    check(app / "settings.rs", required=["self.onboarding = 99;", "self.update_check = false;", "self.whats_new = false;", "self.ai_access = false;"])
    print("[patch_orbit_taskmgr] Orbit navigation, branding controls, update paths and settings hooks verified.")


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
    patch_settings_redirect_and_pages(root)
    patch_layout_and_clutter(root)
    patch_settings_and_hot_reload(root)
    patch_rebrand(root)
    verify_integration(root)
    res = Path(__file__).resolve().parents[1] / "crates/shell/res"
    # Windows file properties follow Orbit. Internal protocol versions stay upstream.
    resource = root / "build-support/app-resource.rs"
    replace_exact(resource, "let version = program.version;", 'let version = if program.bin == "argus" { "1.6.0" } else { program.version };', "Orbit file version")
    replace_exact(resource, "quote(&icon.display().to_string())", r'icon.display().to_string().trim_start_matches(r"\\?\").replace(char::from(92), "/")', "portable RC path")
    icons = root / "resources/icons"
    (icons / "icon.ico").write_bytes((res / "smooth.ico").read_bytes())
    svg = (res / "smooth.svg").read_text(encoding="utf-8").replace('><g ', '><rect width="128" height="128" rx="28" fill="#09090b"/><g ', 1)
    for logo in [root / "resources/logo.svg", *icons.glob("logo-*.svg")]:
        logo.write_text(svg, encoding="utf-8")
    print("[patch_orbit_taskmgr] Applied deep Orbit Task Manager patches successfully.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
