//! Unified configuration sync and Task Scheduler warm-up for Orbit Files and Orbit Task Manager.
use crate::install::set_warmup_task;
use crate::modules::{files_exe, taskmgr_exe, ModulePack};
use serde_json::{json, Value};
use smooth_core::config::{Config, Glass, Lang, Theme};
use smooth_core::store::write_atomic;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

pub const FILES_TASK: &str = "SmoothOrbit-Files-Warmup";
pub const TASKMGR_TASK: &str = "SmoothOrbit-TaskManager-Warmup";

fn files_root(exe: &Path) -> Option<PathBuf> {
    let parent = exe.parent()?;
    if parent
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("current"))
    {
        parent.parent().map(Path::to_path_buf)
    } else {
        Some(parent.to_path_buf())
    }
}

fn theme_name(t: Theme) -> &'static str {
    match t {
        Theme::Dark => "dark",
        Theme::Light => "light",
        Theme::Auto => "system",
    }
}

fn backdrop_name(g: Glass) -> &'static str {
    match g {
        Glass::Live => "acrylic",
        Glass::Wallpaper => "mica",
        Glass::Solid => "solid",
    }
}

fn files_lang_name(l: Lang) -> &'static str {
    match l {
        Lang::Ru => "ru-RU",
        Lang::En => "en",
        Lang::Auto => "system",
    }
}

fn taskmgr_lang_name(l: Lang) -> &'static str {
    match l {
        Lang::Ru => "ru-RU",
        Lang::En => "en-US",
        Lang::Auto => "system",
    }
}

/// Non-destructively patch top-level keys in a TOML settings file, preserving all `[table]` sections,
/// multi-line arrays, nested structures, and unrelated user keys (such as `session_tabs`, `window`,
/// `[columns]`, `[menu]`). Refuses to overwrite a corrupt existing file.
pub fn patch_toml_top_level(existing: &str, updates: &[(&str, toml::Value)]) -> Result<String, String> {
    let mut table: toml::Table = if existing.trim().is_empty() {
        toml::Table::new()
    } else {
        toml::from_str(existing).map_err(|e| format!("parse settings.toml: {e}"))?
    };
    for (k, v) in updates {
        table.insert((*k).to_string(), v.clone());
    }
    let mut out = toml::to_string_pretty(&table).map_err(|e| format!("serialize settings.toml: {e}"))?;
    if !out.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

fn build_files_updates(cfg: &Config, accent_hex: &str) -> Vec<(&'static str, toml::Value)> {
    let view = match cfg.bar.files_view.as_str() {
        "adaptive" | "details" | "grid" | "list" => cfg.bar.files_view.as_str(),
        _ => "adaptive",
    };
    let mut updates = vec![
        // Dedup & safety locks: Orbit owns shell, dock, search, updates, and PDF preview.
        ("auto_update", toml::Value::Boolean(false)),
        ("show_whats_new", toml::Value::Boolean(false)),
        ("donate_never", toml::Value::Boolean(true)),
        ("tips_off", toml::Value::Boolean(true)),
        ("star_asked", toml::Value::Boolean(true)),
        ("quick_setup_closed", toml::Value::Boolean(true)),
        ("dock_enabled", toml::Value::Boolean(false)),
        ("quick_search", toml::Value::Boolean(false)),
        ("directlook_enabled", toml::Value::Boolean(cfg.bar.files_preview)),
        ("hypersnip_snip", toml::Value::Boolean(false)),
        ("ferry_enabled", toml::Value::Boolean(false)),
        ("hide_app_name_in_title", toml::Value::Boolean(true)),
        ("preview_pdf_own", toml::Value::Boolean(true)),
        ("hide_tray_icon", toml::Value::Boolean(true)),
        // Unified Orbit File Manager settings.
        ("run_in_background", toml::Value::Boolean(cfg.bar.files_preload)),
        ("catch_explorer_windows", toml::Value::Boolean(cfg.bar.replace_explorer && cfg.bar.files_catch_explorer)),
        ("default_view", toml::Value::String(view.into())),
        ("preview_open", toml::Value::Boolean(cfg.bar.files_preview)),
        ("show_hidden", toml::Value::Boolean(cfg.bar.files_show_hidden)),
        ("show_extensions", toml::Value::Boolean(cfg.bar.files_show_extensions)),
        ("calculate_folder_sizes", toml::Value::Boolean(cfg.bar.files_folder_sizes)),
        ("browse_archives", toml::Value::Boolean(cfg.bar.files_browse_archives)),
        ("git_integration", toml::Value::Boolean(cfg.bar.files_git)),
    ];
    {
        let chosen = if accent_hex.trim().is_empty() {
            cfg.look.accent.as_str()
        } else {
            accent_hex
        };
        let hex = chosen.trim().trim_start_matches('#');
        if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            updates.push((
                "accent_color",
                toml::Value::String(format!("#{}", hex.to_ascii_lowercase())),
            ));
            updates.push(("accent_active_tab", toml::Value::Boolean(true)));
        }
        updates.push(("theme", toml::Value::String(theme_name(cfg.look.theme).into())));
        updates.push((
            "backdrop",
            toml::Value::String(backdrop_name(cfg.look.glass).into()),
        ));
        updates.push((
            "language",
            toml::Value::String(files_lang_name(cfg.general.language).into()),
        ));
    }
    updates
}

fn read_settings(path: &Path) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(contents) => Ok(contents),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn sync_files(cfg: &Config, accent_hex: &str) -> Result<(), String> {
    let Some(exe) = files_exe() else { return Ok(()) };
    let Some(root) = files_root(&exe) else { return Ok(()) };
    let data = root.join("data");
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    let settings_path = data.join("settings.toml");
    let existing = read_settings(&settings_path)?;
    let updates = build_files_updates(cfg, accent_hex);
    let patched = patch_toml_top_level(&existing, &updates)?;
    if patched != existing {
        write_atomic(&settings_path, patched.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn patch_taskmgr_json(existing: &str, cfg: &Config, accent_hex: &str) -> Result<String, String> {
    let mut obj: serde_json::Map<String, Value> = if existing.trim().is_empty() {
        serde_json::Map::new()
    } else {
        serde_json::from_str(existing).map_err(|e| format!("parse settings.json: {e}"))?
    };

    // Dedup & safety locks.
    obj.insert("onboarding".into(), json!(99));
    obj.insert("seenVersion".into(), json!("0.10.1"));
    obj.insert("updateCheck".into(), json!(false));
    obj.insert("updateNotify".into(), json!(false));
    obj.insert("whatsNew".into(), json!(false));
    obj.insert("seenVersion".into(), json!("1.7.0"));
    obj.insert("hotkeyEnabled".into(), json!(false));
    obj.insert("trayVisible".into(), json!(false));
    obj.insert("trayCard".into(), json!(false));

    let desk = obj.entry("desktopMonitor").or_insert_with(|| json!({}));
    if let Some(m) = desk.as_object_mut() {
        m.insert("enabled".into(), json!(false));
    } else {
        *desk = json!({ "enabled": false });
    }
    let tb = obj.entry("taskbarMonitor").or_insert_with(|| json!({}));
    if let Some(m) = tb.as_object_mut() {
        m.insert("enabled".into(), json!(false));
    } else {
        *tb = json!({ "enabled": false });
    }

    // Unified Orbit Task Manager settings.
    let interval = match cfg.bar.taskmgr_interval {
        500 | 1000 | 2000 | 5000 | 10_000 | 30_000 => cfg.bar.taskmgr_interval,
        _ => 5000,
    };
    obj.insert("closeToTray".into(), json!(cfg.bar.taskmgr_preload));
    obj.insert("history".into(), json!(cfg.bar.taskmgr_history));
    obj.insert("hardwareAcceleration".into(), json!(cfg.bar.taskmgr_hw_accel));
    obj.insert("trayInterval".into(), json!(interval));
    obj.insert("minimizedInterval".into(), json!(interval));

    {
        obj.insert("theme".into(), json!(theme_name(cfg.look.theme)));
        obj.insert("language".into(), json!(taskmgr_lang_name(cfg.general.language)));
        let chosen = if accent_hex.trim().is_empty() {
            cfg.look.accent.as_str()
        } else {
            accent_hex
        };
        let hex = chosen.trim().trim_start_matches('#');
        if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            obj.insert("accentColor".into(), json!(format!("#{}", hex.to_ascii_lowercase())));
        }
    }

    serde_json::to_string_pretty(&obj).map(|s| s + "\n").map_err(|e| e.to_string())
}

fn taskmgr_config_paths() -> Vec<PathBuf> {
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    vec![appdata.join("dev.smoothorbit.taskmanager").join("settings.json")]
}

pub fn sync_taskmgr(cfg: &Config, accent_hex: &str) -> Result<(), String> {
    if taskmgr_exe().is_none() {
        return Ok(());
    }
    for path in taskmgr_config_paths() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let existing = read_settings(&path)?;
        let patched = patch_taskmgr_json(&existing, cfg, accent_hex)?;
        if patched != existing {
            write_atomic(&path, patched.as_bytes()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn pull_from_modules(cfg: &mut Config) -> bool {
    let mut changed = false;
    if let Some(exe) = files_exe() {
        if let Some(root) = files_root(&exe) {
            let path = root.join("data").join("settings.toml");
            if let Ok(text) = std::fs::read_to_string(&path) {
                if pull_files_toml(&text, cfg) {
                    changed = true;
                }
            }
        }
    }
    if taskmgr_exe().is_some() {
        for path in taskmgr_config_paths() {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if pull_taskmgr_json(&text, cfg) {
                    changed = true;
                }
                break;
            }
        }
    }
    changed
}

pub fn pull_files_toml(text: &str, cfg: &mut Config) -> bool {
    let Ok(t) = toml::from_str::<toml::Table>(text) else { return false };
    let mut changed = false;
    if let Some(v) = t.get("default_view").and_then(toml::Value::as_str) {
        if matches!(v, "adaptive" | "details" | "grid" | "list") && cfg.bar.files_view != v {
            cfg.bar.files_view = v.to_string();
            changed = true;
        }
    }
    macro_rules! pull_bool {
        ($key:literal, $field:ident) => {
            if let Some(b) = t.get($key).and_then(toml::Value::as_bool) {
                if cfg.bar.$field != b {
                    cfg.bar.$field = b;
                    changed = true;
                }
            }
        };
    }
    pull_bool!("preview_open", files_preview);
    pull_bool!("show_hidden", files_show_hidden);
    pull_bool!("show_extensions", files_show_extensions);
    pull_bool!("calculate_folder_sizes", files_folder_sizes);
    pull_bool!("browse_archives", files_browse_archives);
    pull_bool!("git_integration", files_git);
    if cfg.bar.replace_explorer {
        pull_bool!("catch_explorer_windows", files_catch_explorer);
    }
    changed
}

pub fn pull_taskmgr_json(text: &str, cfg: &mut Config) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return false };
    let mut changed = false;
    if let Some(b) = v.get("history").and_then(Value::as_bool) {
        if cfg.bar.taskmgr_history != b {
            cfg.bar.taskmgr_history = b;
            changed = true;
        }
    }
    if let Some(b) = v.get("hardwareAcceleration").and_then(Value::as_bool) {
        if cfg.bar.taskmgr_hw_accel != b {
            cfg.bar.taskmgr_hw_accel = b;
            changed = true;
        }
    }
    if let Some(ms) = v.get("minimizedInterval").and_then(Value::as_u64).map(|x| x as u32) {
        if matches!(ms, 500 | 1000 | 2000 | 5000 | 10_000 | 30_000) && cfg.bar.taskmgr_interval != ms {
            cfg.bar.taskmgr_interval = ms;
            changed = true;
        }
    }
    changed
}

pub fn sync_all(cfg: &Config, accent_hex: &str) {
    if let Err(e) = sync_files(cfg, accent_hex) {
        eprintln!("[module_sync] sync_files failed: {e}");
    }
    if let Err(e) = sync_taskmgr(cfg, accent_hex) {
        eprintln!("[module_sync] sync_taskmgr failed: {e}");
    }
}

fn is_running_in(exe: &Path) -> bool {
    crate::modules::is_exe_running(exe)
}

fn spawn_bg(exe: &Path, arg: &str) {
    if let Err(e) = Command::new(exe)
        .arg(arg)
        .current_dir(exe.parent().unwrap_or_else(|| Path::new(".")))
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        eprintln!("[module_sync] spawn_bg({}): {e}", exe.display());
    }
}

pub fn apply_warmups(cfg: &Config, start_now: bool) {
    let files_on = ModulePack::Files.installed() && cfg.bar.files_preload;
    if files_on {
        if let Some(exe) = files_exe() {
            if let Err(e) = set_warmup_task(FILES_TASK, &exe, "--background", true) {
                eprintln!("[module_sync] files warmup task: {e}");
            }
            if start_now && !is_running_in(&exe) {
                spawn_bg(&exe, "--background");
            }
        }
    } else if let Err(e) = set_warmup_task(FILES_TASK, Path::new(""), "", false) {
        eprintln!("[module_sync] disable files warmup task: {e}");
    }

    // If an admin-protected Orbit Task Manager is installed under Program Files, leave its
    // elevated Scheduled Task untouched and never spawn a duplicate Limited instance.
    if crate::modules::taskmgr_protected_exe().is_some() {
        return;
    }

    // Avoid pre-launching a Limited-token Task Manager when admin mode is requested without an isolated grant,
    // so Ctrl+Shift+Esc does not raise a non-elevated instance instead of prompting via UAC.
    let tm_can_warmup = !cfg.bar.taskmgr_admin || crate::modules::taskmgr_admin_grant_ready();
    let tm_on = ModulePack::TaskManager.installed() && cfg.bar.taskmgr_preload && tm_can_warmup;
    if tm_on {
        if let Some(exe) = taskmgr_exe() {
            if let Err(e) = set_warmup_task(TASKMGR_TASK, &exe, "--hidden", true) {
                eprintln!("[module_sync] taskmgr warmup task: {e}");
            }
            if start_now && !is_running_in(&exe) && !crate::modules::is_taskmgr_running_elevated() {
                spawn_bg(&exe, "--hidden");
            }
        }
    } else if let Err(e) = set_warmup_task(TASKMGR_TASK, Path::new(""), "", false) {
        eprintln!("[module_sync] disable taskmgr warmup task: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_defaults_and_existing_profiles() {
        let mut cfg = Config::default();
        for bad in ["{", "[]", "null"] {
            assert!(patch_taskmgr_json(bad, &cfg, "").is_err());
        }
        let profile = r#"{"whatsNew":true,"updateCheck":true,"seenVersion":"0.8.0","historyDir":"keep"}"#;
        for src in ["", profile] {
            let out = patch_taskmgr_json(src, &cfg, "#ABCDEF").unwrap();
            let v: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(v["whatsNew"], false);
            assert_eq!(v["updateCheck"], false);
            assert_eq!(v["accentColor"], "#abcdef");
            if !src.is_empty() { assert_eq!(v["historyDir"], "keep"); }
            assert_eq!(patch_taskmgr_json(&out, &cfg, "#abcdef").unwrap(), out);
        }
        cfg.bar.replace_explorer = false;
        cfg.bar.files_catch_explorer = true;
        let updates = build_files_updates(&cfg, "");
        assert!(updates.contains(&("catch_explorer_windows", toml::Value::Boolean(false))));
    }

    #[test]
    fn toml_patch_preserves_tables_and_unrelated_keys() {
        let src = "auto_update = true\ndock_enabled = true\nsession_tabs = [\"C:\\\\Work\"]\ntheme = \"light\"\n\n[columns]\nsize = true\n\n[menu]\ngit_menu = true\n";
        let mut cfg = Config::default();
        cfg.look.theme = Theme::Dark;
        cfg.look.glass = Glass::Wallpaper;
        cfg.general.language = Lang::Ru;
        cfg.bar.files_show_hidden = true;
        cfg.bar.files_view = "details".into();

        let out = patch_toml_top_level(src, &build_files_updates(&cfg, "#ff872d")).unwrap();
        let parsed: toml::Table = toml::from_str(&out).unwrap();
        assert_eq!(parsed["auto_update"].as_bool(), Some(false));
        assert_eq!(parsed["dock_enabled"].as_bool(), Some(false));
        assert_eq!(parsed["directlook_enabled"].as_bool(), Some(true));
        assert_eq!(parsed["preview_pdf_own"].as_bool(), Some(true));
        assert_eq!(parsed["hide_app_name_in_title"].as_bool(), Some(true));
        assert_eq!(parsed["hide_tray_icon"].as_bool(), Some(true));
        assert_eq!(parsed["session_tabs"][0].as_str(), Some("C:\\Work"));
        assert_eq!(parsed["theme"].as_str(), Some("dark"));
        assert_eq!(parsed["accent_color"].as_str(), Some("#ff872d"));
        assert_eq!(parsed["backdrop"].as_str(), Some("mica"));
        assert_eq!(parsed["language"].as_str(), Some("ru-RU"));
        assert_eq!(parsed["show_hidden"].as_bool(), Some(true));
        assert_eq!(parsed["default_view"].as_str(), Some("details"));
        assert_eq!(parsed["columns"]["size"].as_bool(), Some(true));
        assert_eq!(parsed["menu"]["git_menu"].as_bool(), Some(true));

        let out_no_accent = patch_toml_top_level(&out, &build_files_updates(&cfg, "")).unwrap();
        let parsed2: toml::Table = toml::from_str(&out_no_accent).unwrap();
        assert_eq!(parsed2["accent_color"].as_str(), Some("#ff872d"));
    }

    #[test]
    fn toml_patch_preserves_multiline_arrays_and_nested_strings() {
        let src = r#"auto_update = true
session_tabs = [
    "",
    "shell:RecycleBinFolder",
]
recent_changes = [
    [
    "date_format",
    """
""",
    1798630298605,
],
    [
    "theme",
    """
dark
""",
    1798630256683,
],
]
window_bounds = [
    286.0,
    228.0,
    1280.0,
    949.3333129882813,
    0.0,
]
monitor_pos = [
    "78692035-3a04-52f3-a2bf-1133155ae828",
    [
    286.0,
    228.0,
],
]
theme = "light"

[archive_choices]
zip = "here"

[columns]
size = true
width = [
    130,
    240,
]

[menu]
git_menu = true
"#;
        let mut cfg = Config::default();
        cfg.look.theme = Theme::Dark;
        cfg.look.glass = Glass::Solid;
        cfg.general.language = Lang::Ru;

        let out = patch_toml_top_level(src, &build_files_updates(&cfg, "#f08e46")).unwrap();
        let parsed: toml::Table = toml::from_str(&out).unwrap();
        assert_eq!(parsed["auto_update"].as_bool(), Some(false));
        assert_eq!(parsed["dock_enabled"].as_bool(), Some(false));
        assert_eq!(parsed["directlook_enabled"].as_bool(), Some(true));
        assert_eq!(parsed["preview_pdf_own"].as_bool(), Some(true));
        assert_eq!(parsed["hide_app_name_in_title"].as_bool(), Some(true));
        assert_eq!(parsed["hide_tray_icon"].as_bool(), Some(true));
        assert_eq!(parsed["theme"].as_str(), Some("dark"));
        assert_eq!(parsed["backdrop"].as_str(), Some("solid"));
        assert_eq!(parsed["language"].as_str(), Some("ru-RU"));
        assert_eq!(parsed["accent_color"].as_str(), Some("#f08e46"));
        assert_eq!(parsed["session_tabs"][0].as_str(), Some(""));
        assert_eq!(parsed["session_tabs"][1].as_str(), Some("shell:RecycleBinFolder"));
        assert_eq!(parsed["recent_changes"][0][0].as_str(), Some("date_format"));
        assert_eq!(parsed["recent_changes"][1][1].as_str(), Some("dark\n"));
        assert_eq!(parsed["window_bounds"][2].as_float(), Some(1280.0));
        assert_eq!(
            parsed["monitor_pos"][0].as_str(),
            Some("78692035-3a04-52f3-a2bf-1133155ae828")
        );
        assert_eq!(parsed["monitor_pos"][1][0].as_float(), Some(286.0));
        assert_eq!(parsed["archive_choices"]["zip"].as_str(), Some("here"));
        assert_eq!(parsed["columns"]["width"][0].as_integer(), Some(130));
        assert_eq!(parsed["menu"]["git_menu"].as_bool(), Some(true));
    }

    #[test]
    fn toml_patch_handles_empty_and_rejects_corrupt() {
        let cfg = Config::default();
        let updates = build_files_updates(&cfg, "#ff872d");
        let empty_out = patch_toml_top_level("", &updates).unwrap();
        let parsed: toml::Table = toml::from_str(&empty_out).unwrap();
        assert_eq!(parsed["preview_pdf_own"].as_bool(), Some(true));

        let broken = "    \"\",\n    \"shell:RecycleBinFolder\",\n]\n";
        assert!(patch_toml_top_level(broken, &updates).is_err());
    }

    #[test]
    fn taskmgr_json_patch_locks_clutter_and_syncs_look() {
        let src = r#"{"updateCheck":true,"hotkeyEnabled":true,"trayVisible":true,"customKeep":"ok","desktopMonitor":{"enabled":true,"alpha":80}}"#;
        let mut cfg = Config::default();
        cfg.look.theme = Theme::Light;
        cfg.general.language = Lang::En;
        cfg.bar.taskmgr_interval = 10_000;
        cfg.bar.taskmgr_hw_accel = false;

        let out = patch_taskmgr_json(src, &cfg, "#f08e46").unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["customKeep"], "ok");
        assert_eq!(v["updateCheck"], false);
        assert_eq!(v["hotkeyEnabled"], false);
        assert_eq!(v["trayVisible"], false);
        assert_eq!(v["onboarding"], 99);
        assert_eq!(v["desktopMonitor"]["enabled"], false);
        assert_eq!(v["desktopMonitor"]["alpha"], 80);
        assert_eq!(v["taskbarMonitor"]["enabled"], false);
        assert_eq!(v["theme"], "light");
        assert_eq!(v["language"], "en-US");
        assert_eq!(v["accentColor"], "#f08e46");
        assert_eq!(v["trayInterval"], 10_000);
        assert_eq!(v["hardwareAcceleration"], false);

        let out_no_accent = patch_taskmgr_json(&out, &cfg, "").unwrap();
        let v2: Value = serde_json::from_str(&out_no_accent).unwrap();
        assert_eq!(v2["accentColor"], "#f08e46");
    }

    #[test]
    fn pull_from_modules_reads_user_edits_back() {
        let mut cfg = Config::default();
        let toml_src = "default_view = \"grid\"\npreview_open = false\nshow_hidden = true\nshow_extensions = false\ncalculate_folder_sizes = true\nbrowse_archives = false\ngit_integration = false\ncatch_explorer_windows = false\n";
        assert!(pull_files_toml(toml_src, &mut cfg));
        assert_eq!(cfg.bar.files_view, "grid");
        assert!(!cfg.bar.files_preview);
        assert!(cfg.bar.files_show_hidden);
        assert!(!cfg.bar.files_show_extensions);
        assert!(cfg.bar.files_folder_sizes);
        assert!(!cfg.bar.files_browse_archives);
        assert!(!cfg.bar.files_git);
        assert!(!pull_files_toml(toml_src, &mut cfg));

        let json_src = r#"{"history":true,"hardwareAcceleration":false,"minimizedInterval":10000}"#;
        assert!(pull_taskmgr_json(json_src, &mut cfg));
        assert!(cfg.bar.taskmgr_history);
        assert!(!cfg.bar.taskmgr_hw_accel);
        assert_eq!(cfg.bar.taskmgr_interval, 10_000);
        assert!(!pull_taskmgr_json(json_src, &mut cfg));
    }
}
