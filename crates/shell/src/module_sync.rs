//! Unified configuration sync and Task Scheduler warm-up for Orbit Files and Orbit Task Manager.
use crate::install::set_warmup_task;
use crate::modules::{files_exe, taskmgr_exe, ModulePack};
use serde_json::{json, Value};
use smooth_core::config::{Config, Glass, Lang, Theme};
use smooth_core::store::write_atomic;
use std::collections::BTreeMap;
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
        Lang::Ru => "ru",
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

/// Non-destructively patch top-level keys in a TOML settings file, preserving all `[table]` sections
/// and unrelated user keys (such as `session_tabs`, `window`, `[columns]`, `[menu]`).
pub fn patch_toml_top_level(existing: &str, updates: &[(&str, String)]) -> String {
    let map: BTreeMap<&str, &str> = updates.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut seen = std::collections::HashSet::new();
    let mut top: Vec<String> = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    let mut in_table = false;

    for raw in existing.lines() {
        let trimmed = raw.trim();
        if !in_table && trimmed.starts_with('[') && !trimmed.starts_with("[[") {
            in_table = true;
        } else if !in_table && trimmed.starts_with("[[") {
            in_table = true;
        }
        if in_table {
            rest.push(raw.to_string());
            continue;
        }
        if let Some((lhs, _rhs)) = raw.split_once('=') {
            let key = lhs.trim();
            if let Some(val) = map.get(key) {
                top.push(format!("{key} = {val}"));
                seen.insert(key);
                continue;
            }
        }
        top.push(raw.to_string());
    }

    // Trim trailing blank lines in top section before inserting missing keys.
    while top.last().is_some_and(|l| l.trim().is_empty()) && !rest.is_empty() {
        top.pop();
    }
    for (k, v) in updates {
        if !seen.contains(k) {
            top.push(format!("{k} = {v}"));
        }
    }
    top.sort_by(|a, b| {
        let ka = a.split('=').next().unwrap_or(a).trim();
        let kb = b.split('=').next().unwrap_or(b).trim();
        if a.trim().is_empty() || b.trim().is_empty() {
            std::cmp::Ordering::Equal
        } else {
            ka.cmp(kb)
        }
    });

    let mut out = top.join("\n");
    if !rest.is_empty() {
        if !out.is_empty() && !out.ends_with("\n\n") {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push('\n');
        }
        out.push_str(&rest.join("\n"));
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn build_files_updates(cfg: &Config, accent_hex: &str) -> Vec<(&'static str, String)> {
    let view = match cfg.bar.files_view.as_str() {
        "adaptive" | "details" | "grid" | "list" => cfg.bar.files_view.as_str(),
        _ => "adaptive",
    };
    let mut updates = vec![
        // Dedup & safety locks: Orbit owns shell, dock, search, updates, and PDF preview.
        ("auto_update", "false".into()),
        ("show_whats_new", "false".into()),
        ("donate_never", "true".into()),
        ("tips_off", "true".into()),
        ("star_asked", "true".into()),
        ("quick_setup_closed", "true".into()),
        ("dock_enabled", "false".into()),
        ("quick_search", "false".into()),
        ("hypersnip_snip", "false".into()),
        ("ferry_enabled", "false".into()),
        ("hide_app_name_in_title", "true".into()),
        ("preview_pdf_own", "true".into()),
        ("hide_tray_icon", "true".into()),
        // Unified Orbit File Manager settings.
        ("run_in_background", cfg.bar.files_preload.to_string()),
        ("catch_explorer_windows", cfg.bar.files_catch_explorer.to_string()),
        ("default_view", format!("\"{view}\"")),
        ("preview_open", cfg.bar.files_preview.to_string()),
        ("show_hidden", cfg.bar.files_show_hidden.to_string()),
        ("show_extensions", cfg.bar.files_show_extensions.to_string()),
        ("calculate_folder_sizes", cfg.bar.files_folder_sizes.to_string()),
        ("browse_archives", cfg.bar.files_browse_archives.to_string()),
        ("git_integration", cfg.bar.files_git.to_string()),
    ];
    if cfg.bar.files_sync_look {
        let chosen = if accent_hex.trim().is_empty() {
            cfg.look.accent.as_str()
        } else {
            accent_hex
        };
        let hex = chosen.trim().trim_start_matches('#');
        if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            updates.push(("accent_color", format!("\"#{}\"", hex.to_ascii_lowercase())));
            updates.push(("accent_active_tab", "true".into()));
        }
        updates.push(("theme", format!("\"{}\"", theme_name(cfg.look.theme))));
        updates.push(("backdrop", format!("\"{}\"", backdrop_name(cfg.look.glass))));
        updates.push(("language", format!("\"{}\"", files_lang_name(cfg.general.language))));
    }
    updates
}

pub fn sync_files(cfg: &Config, accent_hex: &str) -> Result<(), String> {
    let Some(exe) = files_exe() else { return Ok(()) };
    let Some(root) = files_root(&exe) else { return Ok(()) };
    let data = root.join("data");
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    let settings_path = data.join("settings.toml");
    let existing = std::fs::read_to_string(&settings_path).unwrap_or_default();
    let updates = build_files_updates(cfg, accent_hex);
    let patched = patch_toml_top_level(&existing, &updates);
    if patched != existing {
        write_atomic(&settings_path, patched.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn patch_taskmgr_json(existing: &str, cfg: &Config) -> String {
    let mut obj = serde_json::from_str::<Value>(existing)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    // Dedup & safety locks.
    obj.insert("onboarding".into(), json!(99));
    obj.insert("seenVersion".into(), json!("0.10.1"));
    obj.insert("updateCheck".into(), json!(false));
    obj.insert("updateNotify".into(), json!(false));
    obj.insert("whatsNew".into(), json!(false));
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

    if cfg.bar.taskmgr_sync_look {
        obj.insert("theme".into(), json!(theme_name(cfg.look.theme)));
        obj.insert("language".into(), json!(taskmgr_lang_name(cfg.general.language)));
    }

    serde_json::to_string_pretty(&Value::Object(obj)).unwrap_or_else(|_| "{}".into()) + "\n"
}

fn taskmgr_config_paths() -> Vec<PathBuf> {
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    let mut paths = vec![appdata.join("dev.smoothorbit.taskmanager").join("settings.json")];
    if let Some(exe) = taskmgr_exe() {
        if exe
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("Argus.exe"))
        {
            paths.push(appdata.join("dev.argus.taskmanager").join("settings.json"));
        }
    }
    paths
}

pub fn sync_taskmgr(cfg: &Config) -> Result<(), String> {
    if taskmgr_exe().is_none() {
        return Ok(());
    }
    for path in taskmgr_config_paths() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let patched = patch_taskmgr_json(&existing, cfg);
        if patched != existing {
            write_atomic(&path, patched.as_bytes()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn sync_all(cfg: &Config, accent_hex: &str) {
    let _ = sync_files(cfg, accent_hex);
    let _ = sync_taskmgr(cfg);
}

fn is_running_in(exe: &Path) -> bool {
    let Some(stem) = exe.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let target = exe.to_string_lossy().replace('\'', "''");
    let script = format!(
        "if (Get-Process -Name '{stem}' -ErrorAction SilentlyContinue | Where-Object {{ try {{ $_.Path -and ([IO.Path]::GetFullPath($_.Path) -ieq [IO.Path]::GetFullPath('{target}')) }} catch {{ $false }} }}) {{ exit 0 }} else {{ exit 1 }}"
    );
    Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn spawn_bg(exe: &Path, arg: &str) {
    let _ = Command::new(exe)
        .arg(arg)
        .current_dir(exe.parent().unwrap_or_else(|| Path::new(".")))
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn apply_warmups(cfg: &Config, start_now: bool) {
    let files_on = ModulePack::Files.installed() && cfg.bar.files_preload;
    if files_on {
        if let Some(exe) = files_exe() {
            let _ = set_warmup_task(FILES_TASK, &exe, "--background", true);
            if start_now && !is_running_in(&exe) {
                spawn_bg(&exe, "--background");
            }
        }
    } else {
        let _ = set_warmup_task(FILES_TASK, Path::new(""), "", false);
    }

    let tm_on = ModulePack::TaskManager.installed() && cfg.bar.taskmgr_preload;
    if tm_on {
        if let Some(exe) = taskmgr_exe() {
            let _ = set_warmup_task(TASKMGR_TASK, &exe, "--hidden", true);
            if start_now && !is_running_in(&exe) {
                spawn_bg(&exe, "--hidden");
            }
        }
    } else {
        let _ = set_warmup_task(TASKMGR_TASK, Path::new(""), "", false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_patch_preserves_tables_and_unrelated_keys() {
        let src = "auto_update = true\ndock_enabled = true\nsession_tabs = [\"C:\\\\Work\"]\ntheme = \"light\"\n\n[columns]\nsize = true\n\n[menu]\ngit_menu = true\n";
        let mut cfg = Config::default();
        cfg.look.theme = Theme::Dark;
        cfg.look.glass = Glass::Wallpaper;
        cfg.general.language = Lang::Ru;
        cfg.bar.files_show_hidden = true;
        cfg.bar.files_view = "details".into();

        let out = patch_toml_top_level(src, &build_files_updates(&cfg, "#ff872d"));
        assert!(out.contains("auto_update = false"));
        assert!(out.contains("dock_enabled = false"));
        assert!(out.contains("preview_pdf_own = true"));
        assert!(out.contains("hide_app_name_in_title = true"));
        assert!(out.contains("hide_tray_icon = true"));
        assert!(out.contains("session_tabs = [\"C:\\\\Work\"]"));
        assert!(out.contains("theme = \"dark\""));
        assert!(out.contains("accent_color = \"#ff872d\""));
        assert!(out.contains("backdrop = \"mica\""));
        assert!(out.contains("language = \"ru\""));
        assert!(out.contains("show_hidden = true"));
        assert!(out.contains("default_view = \"details\""));
        assert!(out.contains("[columns]\nsize = true"));
        assert!(out.contains("[menu]\ngit_menu = true"));

        let out_no_accent = patch_toml_top_level(&out, &build_files_updates(&cfg, ""));
        assert!(out_no_accent.contains("accent_color = \"#ff872d\""));
        assert!(!out_no_accent.contains("accent_color = \"\""));
    }

    #[test]
    fn taskmgr_json_patch_locks_clutter_and_syncs_look() {
        let src = r#"{"updateCheck":true,"hotkeyEnabled":true,"trayVisible":true,"customKeep":"ok","desktopMonitor":{"enabled":true,"alpha":80}}"#;
        let mut cfg = Config::default();
        cfg.look.theme = Theme::Light;
        cfg.general.language = Lang::En;
        cfg.bar.taskmgr_interval = 10_000;
        cfg.bar.taskmgr_hw_accel = false;

        let out = patch_taskmgr_json(src, &cfg);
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
        assert_eq!(v["trayInterval"], 10_000);
        assert_eq!(v["hardwareAcceleration"], false);
    }
}
