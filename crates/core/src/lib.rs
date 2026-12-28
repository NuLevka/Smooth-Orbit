//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod calc;
pub mod changelog;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod quickadd;
pub mod removal;
pub mod search;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// Product identity and semantic release metadata.
pub const APP: &str = "Smooth Orbit";
pub const BRAND: &str = APP;
pub const VERSION: &str = "1.2.0";
pub const BUILD: &str = "1.2.0";
pub const EDITION_DESC: &str = "Autonomous Windows hub by Nulevka";
pub const RELEASE_DATE: &str = "2026-12-29";
pub const UPDATE_REPO: Option<&str> = Some("NuLevka/Smooth-Orbit");
pub const HIGHLIGHTS: &str = "Standalone converter widget, native built-in hub modules and expanded customization.";
pub fn module(name:&str) -> bool {
    std::env::current_exe().is_ok_and(|p|p.with_file_name(name).is_file())
}
pub fn edition() -> &'static str { if module("Syncthing.md") {"Enhanced"} else {"Standard"} }
pub fn update_asset() -> &'static str {
    if module("Syncthing.md") {"Smooth-Orbit-Enhanced-Full.zip"} else {"Smooth-Orbit-Standard-Full.zip"}
}
pub fn version_line() -> String { format!("{APP} v{VERSION} (build {BUILD} · {})",edition()) }
