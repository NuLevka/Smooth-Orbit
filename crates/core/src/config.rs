//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(OledDim { Off, Primary, All });
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Meter {
    Memory,
    Cpu,
    Gpu,
    Network,
    Disk,
}
impl Meter {
    pub const ALL: &'static [Meter] = &[Meter::Memory, Meter::Cpu, Meter::Gpu, Meter::Network, Meter::Disk];
    pub fn island(self) -> Island {
        match self {
            Meter::Memory => Island::Memory,
            Meter::Cpu => Island::Cpu,
            Meter::Gpu => Island::Gpu,
            Meter::Network => Island::Network,
            Meter::Disk => Island::Disk,
        }
    }
    pub fn from_island(i: Island) -> Option<Meter> {
        match i {
            Island::Memory => Some(Meter::Memory),
            Island::Cpu => Some(Meter::Cpu),
            Island::Gpu => Some(Meter::Gpu),
            Island::Network => Some(Meter::Network),
            Island::Disk => Some(Meter::Disk),
            _ => None,
        }
    }
}
choice!(
    /// Whether system meters sit in one combined island or as separate islands.
    MeterLayout { Combined, Separate }
);
choice!(
    /// Visual density of the system widget.
    MeterStyle { Balanced, Compact, Detailed }
);
choice!(
    /// Where a hardware temperature readout is shown.
    TempShow { Panel, Both, Off }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lang {
    #[default]
    #[serde(alias = "pl")]
    Auto,
    En,
    Ru,
}
impl Lang {
    pub const ALL: &'static [Lang] = &[Lang::Auto, Lang::En, Lang::Ru];
}
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Gpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    Files,
    Convert,
    Sync,
    Vpn,
    Halo,
    Stash,
}

impl Island {
    pub const ALL: &'static [Island] =
        &[Island::Status, Island::Pill, Island::Apps, Island::Memory, Island::Cpu, Island::Gpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper, Island::Tray, Island::Files, Island::Convert, Island::Sync, Island::Vpn, Island::Halo, Island::Stash];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status | Island::Files | Island::Convert | Island::Sync | Island::Vpn | Island::Halo | Island::Stash)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub meters: Meters,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Win+Shift+T captures a screen region and runs Windows OCR.
    pub ocr_key: bool,
    /// Win+Ctrl+T pins/unpins the active window on top.
    pub topmost_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    pub update_notify: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    /// Hide standard 1px DWM window borders while preserving rounded corners.
    pub borderless_windows: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandPos {
    /// Normalized screen center coordinates (0.0..=1.0) so positions survive DPI/resolution changes.
    pub x: f32,
    pub y: f32,
    /// When true, dragging is blocked and the widget stays pinned at `(x, y)`.
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    pub oled_dim: OledDim,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub show_incy: bool,
    pub show_files: bool,
    pub show_converter: bool,
    pub localsend: bool,
    pub conversion: bool,
    pub file_preview: bool,
    pub preview_prefer_builtin: bool,
    pub paste_file: bool,
    pub receive_files: bool,
    pub transfer_alias: String,
    pub show_sync: bool,
    pub show_input_language: bool,
    pub show_halo: bool,
    pub halo_in_status: bool,
    /// Minutes before sleeping device batteries hide (0 = never hide).
    pub halo_timeout_min: u32,
    pub halo_low_threshold: u8,
    pub halo_max_bar: u8,
    pub halo_excluded: Vec<String>,
    pub conversion_images: bool,
    pub conversion_pdf: bool,
    pub conversion_media: bool,
    pub conversion_open_folder: bool,
    /// Use the optional File manager module for Win+E and folder links.
    pub replace_explorer: bool,
    /// Register File manager module as default folder handler in HKCU.
    pub files_default: bool,
    /// Preload File manager in the background via Task Scheduler at sign-in.
    #[serde(default = "default_true")]
    pub files_preload: bool,
    /// Redirect Explorer windows opened by other apps into the File manager.
    #[serde(default = "default_true")]
    pub files_catch_explorer: bool,
    /// Default folder view mode (`adaptive`, `details`, `grid`, `list`).
    #[serde(default = "default_files_view")]
    pub files_view: String,
    /// Show the preview pane (built-in PDF preview is always enforced).
    #[serde(default = "default_true")]
    pub files_preview: bool,
    #[serde(default)]
    pub files_show_hidden: bool,
    #[serde(default = "default_true")]
    pub files_show_extensions: bool,
    #[serde(default)]
    pub files_folder_sizes: bool,
    #[serde(default = "default_true")]
    pub files_browse_archives: bool,
    #[serde(default = "default_true")]
    pub files_git: bool,
    /// Use the optional Task Manager module for Ctrl+Shift+Esc and menus.
    pub replace_taskmgr: bool,
    /// Launch Orbit Task Manager with administrator privileges (via protected grant or UAC with graceful fallback).
    #[serde(default = "default_true")]
    pub taskmgr_admin: bool,
    /// Preload Task Manager in the background via Task Scheduler at sign-in.
    #[serde(default)]
    pub taskmgr_preload: bool,
    #[serde(default = "default_true")]
    pub taskmgr_history: bool,
    #[serde(default = "default_true")]
    pub taskmgr_hw_accel: bool,
    #[serde(default = "default_taskmgr_interval")]
    pub taskmgr_interval: u32,
    pub hide_idle_pill: bool,
    pub compact_meters: bool,
    pub start_hides_meters: bool,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// Free/pinned positions for bar islands (Island::Apps is never allowed here).
    pub positions: BTreeMap<Island, IslandPos>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meters {
    // Group 1: What to show
    pub memory: bool,
    pub cpu: bool,
    pub gpu: bool,
    pub network: bool,
    pub disk: bool,
    pub show_values: bool,
    pub show_ram_gb: bool,
    pub show_net_speed: bool,
    pub show_separators: bool,
    pub disk_mode: DiskShows,
    pub cpu_temp: TempShow,
    pub gpu_temp: TempShow,
    // Group 2: How to arrange
    pub order: Vec<Meter>,
    pub mode: MeterLayout,
    pub style: MeterStyle,
    /// 0 = Auto, 1..=3 = explicit column count.
    pub columns: u8,
    // Group 3: Size and appearance
    /// 0.0 = Auto; otherwise clamped 240.0..=1100.0.
    pub panel_width: f32,
    /// 0.0 = Auto; otherwise clamped 180.0..=820.0.
    pub panel_height: f32,
    pub scale: f32,
    pub text_scale: f32,
    pub padding: f32,
    pub radius: f32,
    pub bar_height: f32,
}

impl Meters {
    pub const WIDTH_MIN: f32 = 240.0;
    pub const WIDTH_MAX: f32 = 1100.0;
    pub const HEIGHT_MIN: f32 = 180.0;
    pub const HEIGHT_MAX: f32 = 820.0;
    pub const SCALE_MIN: f32 = 0.75;
    pub const SCALE_MAX: f32 = 1.40;
    pub const TEXT_MIN: f32 = 0.80;
    pub const TEXT_MAX: f32 = 1.35;
    pub const PAD_MIN: f32 = 6.0;
    pub const PAD_MAX: f32 = 28.0;
    pub const RADIUS_MIN: f32 = 8.0;
    pub const RADIUS_MAX: f32 = 28.0;
    pub const BAR_H_MIN: f32 = 32.0;
    pub const BAR_H_MAX: f32 = 52.0;

    pub fn enabled(&self, m: Meter) -> bool {
        match m {
            Meter::Memory => self.memory,
            Meter::Cpu => self.cpu,
            Meter::Gpu => self.gpu,
            Meter::Network => self.network,
            Meter::Disk => self.disk,
        }
    }
    pub fn set_enabled(&mut self, m: Meter, on: bool) {
        match m {
            Meter::Memory => self.memory = on,
            Meter::Cpu => self.cpu = on,
            Meter::Gpu => self.gpu = on,
            Meter::Network => self.network = on,
            Meter::Disk => self.disk = on,
        }
    }
    pub fn toggle(&mut self, m: Meter) {
        let on = !self.enabled(m);
        self.set_enabled(m, on);
    }
    pub fn any_enabled(&self) -> bool {
        self.memory || self.cpu || self.gpu || self.network || self.disk
    }
    pub fn enabled_count(&self) -> usize {
        Meter::ALL.iter().filter(|m| self.enabled(**m)).count()
    }
    pub fn enabled_in_order(&self) -> Vec<Meter> {
        let mut out = Vec::with_capacity(Meter::ALL.len());
        for &m in &self.order {
            if self.enabled(m) && !out.contains(&m) {
                out.push(m);
            }
        }
        for &m in Meter::ALL {
            if self.enabled(m) && !out.contains(&m) {
                out.push(m);
            }
        }
        out
    }
    pub fn move_block(&mut self, m: Meter, delta: isize) {
        let Some(pos) = self.order.iter().position(|x| *x == m) else { return };
        let target = (pos as isize + delta).clamp(0, self.order.len().saturating_sub(1) as isize) as usize;
        if target != pos {
            let item = self.order.remove(pos);
            self.order.insert(target, item);
        }
    }
}

impl Default for Meters {
    fn default() -> Self {
        Self {
            memory: true,
            cpu: true,
            gpu: true,
            network: true,
            disk: true,
            show_values: true,
            show_ram_gb: false,
            show_net_speed: false,
            show_separators: true,
            disk_mode: DiskShows::Free,
            cpu_temp: TempShow::Panel,
            gpu_temp: TempShow::Panel,
            order: Meter::ALL.to_vec(),
            mode: MeterLayout::Combined,
            style: MeterStyle::Balanced,
            columns: 0,
            panel_width: 0.0,
            panel_height: 0.0,
            scale: 1.0,
            text_scale: 1.0,
            padding: 14.0,
            radius: 16.0,
            bar_height: 40.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub everything: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    /// Leave out what looks like a key, a token or a private key.
    pub skip_secrets: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    pub antigravity: Option<bool>,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub brand_colors: bool,
    pub ring_logos: bool,
    pub dual_rings: bool,
    pub history: bool,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Auto,
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            ocr_key: true,
            topmost_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            update_notify: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            borderless_windows: false,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            oled_dim: OledDim::Off,
            reserve_space: true,
            icon_size: 26.0,
            show_incy: false,
            show_files: true,
            show_converter: true,
            localsend: true,
            conversion: true,
            file_preview: true,
            preview_prefer_builtin: true,
            paste_file: true,
            receive_files: false,
            transfer_alias: String::new(),
            show_sync: false,
            show_input_language: true,
            show_halo: true,
            halo_in_status: true,
            halo_timeout_min: 30,
            halo_low_threshold: 20,
            halo_max_bar: 4,
            halo_excluded: vec![],
            conversion_images: true,
            conversion_pdf: true,
            conversion_media: true,
            conversion_open_folder: false,
            replace_explorer: true,
            files_default: false,
            files_preload: true,
            files_catch_explorer: true,
            files_view: default_files_view(),
            files_preview: true,
            files_show_hidden: false,
            files_show_extensions: true,
            files_folder_sizes: false,
            files_browse_archives: true,
            files_git: true,
            replace_taskmgr: true,
            taskmgr_admin: true,
            taskmgr_preload: false,
            taskmgr_history: true,
            taskmgr_hw_accel: true,
            taskmgr_interval: default_taskmgr_interval(),
            hide_idle_pill: true,
            compact_meters: true,
            start_hides_meters: true,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            positions: BTreeMap::new(),
        }
    }
}
fn default_true() -> bool { true }
fn default_files_view() -> String { "adaptive".into() }
fn default_taskmgr_interval() -> u32 { 5000 }

impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, everything: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, skip_secrets: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, codex: true, antigravity: None, sources: vec![], number: Number::Session, count: Count::Left, detail: Detail::Numbers, brand_colors: true, ring_logos: true, dual_rings: true, history: true, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
/// How a tray icon without a GUID is remembered: by its owner and small numeric UID. Large UIDs are
/// often window handles or memory addresses that change on every restart.
pub fn tray_key(owner: &str, number: u32) -> String {
    if number > 0xFFFF {
        format!("{owner}:any")
    } else {
        format!("{owner}:{number}")
    }
}

fn lasting_tray_key(key: &str) -> String {
    let named = !key.starts_with("guid:");
    key.rsplit_once(':').filter(|_| named).and_then(|(owner, n)| Some(tray_key(owner, n.parse().ok()?))).unwrap_or_else(|| key.into())
}

impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let has_meters = t.contains_key("meters");
        let has_bar_order = t.get("bar").and_then(|v| v.as_table()).and_then(|b| b.get("order")).is_some();
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            meters: section(&t, "meters"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        if !has_meters {
            c.meters.show_ram_gb = !c.bar.compact_meters;
            c.meters.disk_mode = c.bar.disk;
            if has_bar_order {
                if !c.bar.order.contains(&Island::Cpu) {
                    c.meters.mode = MeterLayout::Separate;
                    c.meters.cpu = false;
                    c.meters.gpu = false;
                    c.meters.memory = c.bar.order.contains(&Island::Memory);
                    c.meters.disk = c.bar.order.contains(&Island::Disk);
                    c.meters.network = c.bar.order.contains(&Island::Network);
                } else {
                    c.meters.mode = MeterLayout::Combined;
                    c.meters.cpu = true;
                    c.meters.gpu = true;
                    c.meters.memory = c.bar.order.contains(&Island::Memory);
                    c.meters.network = true;
                    c.meters.disk = true;
                }
            }
        }
        c.repair();
        c
    }
    pub fn repair(&mut self) {
        self.bar.receive_files &= self.bar.localsend;
        let mut tray_seen = std::collections::HashSet::new();
        self.bar.tray_pins = self.bar.tray_pins.iter().map(|k| lasting_tray_key(k)).filter(|k| tray_seen.insert(k.clone())).collect();
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        let mut mseen = std::collections::HashSet::new();
        self.meters.order.retain(|m| mseen.insert(*m));
        for &m in Meter::ALL {
            if !self.meters.order.contains(&m) {
                self.meters.order.push(m);
            }
        }
        self.meters.columns = self.meters.columns.min(3);
        let clamp_opt = |v: f32, lo: f32, hi: f32| {
            if !v.is_finite() || v <= 0.0 {
                0.0
            } else {
                v.clamp(lo, hi).round()
            }
        };
        let clamp_f = |v: f32, def: f32, lo: f32, hi: f32| {
            if v.is_finite() { v.clamp(lo, hi) } else { def }
        };
        self.meters.panel_width = clamp_opt(self.meters.panel_width, Meters::WIDTH_MIN, Meters::WIDTH_MAX);
        self.meters.panel_height = clamp_opt(self.meters.panel_height, Meters::HEIGHT_MIN, Meters::HEIGHT_MAX);
        self.meters.scale = clamp_f(self.meters.scale, 1.0, Meters::SCALE_MIN, Meters::SCALE_MAX);
        self.meters.text_scale = clamp_f(self.meters.text_scale, 1.0, Meters::TEXT_MIN, Meters::TEXT_MAX);
        self.meters.padding = clamp_f(self.meters.padding, 14.0, Meters::PAD_MIN, Meters::PAD_MAX).round();
        self.meters.radius = clamp_f(self.meters.radius, 16.0, Meters::RADIUS_MIN, Meters::RADIUS_MAX).round();
        self.meters.bar_height = clamp_f(self.meters.bar_height, 40.0, Meters::BAR_H_MIN, Meters::BAR_H_MAX).round();
        self.bar.compact_meters = !self.meters.show_ram_gb;
        self.bar.disk = self.meters.disk_mode;
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.bar.halo_timeout_min = match self.bar.halo_timeout_min {
            0 | 15 | 30 | 120 => self.bar.halo_timeout_min,
            n if n > 1440 => 30,
            n => n,
        };
        self.bar.halo_low_threshold = match self.bar.halo_low_threshold {
            10 | 15 | 20 | 30 => self.bar.halo_low_threshold,
            _ => 20,
        };
        self.bar.halo_max_bar = match self.bar.halo_max_bar {
            2..=6 => self.bar.halo_max_bar,
            _ => 4,
        };
        self.bar.transfer_alias = self
            .bar
            .transfer_alias
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(48)
            .collect();
        self.bar.positions.remove(&Island::Apps);
        for p in self.bar.positions.values_mut() {
            p.x = if p.x.is_finite() { p.x.clamp(0.0, 1.0) } else { 0.5 };
            p.y = if p.y.is_finite() { p.y.clamp(0.0, 1.0) } else { 0.5 };
        }
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            crate::store::keep_bad(path, "broken.toml");
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn disabled_localsend_revokes_receive_until_new_consent() {
        let mut cfg = super::Config::default();
        cfg.bar.receive_files = true;
        cfg.bar.localsend = false;
        cfg.repair();
        assert!(!cfg.bar.receive_files && cfg.bar.conversion);
        cfg.bar.localsend = true;
        cfg.repair();
        assert!(!cfg.bar.receive_files);
    }
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn bar_positions_round_trip_and_apps_is_stripped() {
        let mut c = Config::default();
        c.bar.positions.insert(Island::Ai, IslandPos { x: 0.25, y: 0.12, locked: true });
        c.bar.positions.insert(Island::Apps, IslandPos { x: 0.8, y: 0.2, locked: true });
        c.bar.positions.insert(Island::Status, IslandPos { x: 1.5, y: -0.4, locked: false });
        c.repair();
        assert!(!c.bar.positions.contains_key(&Island::Apps));
        assert_eq!(c.bar.positions[&Island::Status], IslandPos { x: 1.0, y: 0.0, locked: false });
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(saved.bar.positions, c.bar.positions);
    }

    #[test]
    fn a_tray_icon_is_known_again_after_a_restart() {
        assert_eq!(tray_key("app:chat", 1), "app:chat:1");
        assert_eq!(tray_key("app:chat", 0xFFFF), "app:chat:65535");
        assert_eq!(tray_key("app:synth", 0x000A_04D2), tray_key("app:synth", 0x0021_0B3C));
        let c = Config::parse(
            r#"[bar]
            tray_pins = ["app:synth:656594", "app:chat:1", "guid:00000000000000000000000000656594", "app:synth:2165564"]"#,
        );
        assert_eq!(c.bar.tray_pins, ["app:synth:any", "app:chat:1", "guid:00000000000000000000000000656594"]);
    }
    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn meters_round_trip_clamp_repair_and_migrate() {
        let mut c = Config::default();
        c.meters.disk = false;
        c.meters.network = true;
        c.meters.mode = MeterLayout::Separate;
        c.meters.style = MeterStyle::Detailed;
        c.meters.columns = 2;
        c.meters.panel_width = 520.0;
        c.meters.panel_height = 410.0;
        c.meters.scale = 1.15;
        c.meters.text_scale = 1.1;
        c.meters.padding = 18.0;
        c.meters.radius = 20.0;
        c.meters.bar_height = 44.0;
        c.meters.move_block(Meter::Disk, -4);
        assert_eq!(c.meters.order[0], Meter::Disk);
        let parsed = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(parsed.meters, c.meters);

        // Clamp out-of-range values and repair incomplete/duplicate order
        let bad = Config::parse("[meters]\norder = [\"cpu\", \"cpu\"]\ncolumns = 9\npanel_width = 50.0\npanel_height = 9999.0\nscale = 4.0\ntext_scale = 0.2\npadding = 99.0\nradius = 1.0\nbar_height = 10.0\n");
        assert_eq!(bad.meters.order.len(), 5);
        assert_eq!(bad.meters.order[0], Meter::Cpu);
        assert_eq!(bad.meters.columns, 3);
        assert_eq!(bad.meters.panel_width, Meters::WIDTH_MIN);
        assert_eq!(bad.meters.panel_height, Meters::HEIGHT_MAX);
        assert_eq!(bad.meters.scale, Meters::SCALE_MAX);
        assert_eq!(bad.meters.text_scale, Meters::TEXT_MIN);
        assert_eq!(bad.meters.padding, Meters::PAD_MAX);
        assert_eq!(bad.meters.radius, Meters::RADIUS_MIN);
        assert_eq!(bad.meters.bar_height, Meters::BAR_H_MIN);

        // Legacy migration without [meters]
        let leg_comb = Config::parse("[bar]\norder = [\"pill\", \"cpu\", \"apps\", \"status\"]\ncompact_meters = false\ndisk = \"free\"\n");
        assert_eq!(leg_comb.meters.mode, MeterLayout::Combined);
        assert!(leg_comb.meters.show_ram_gb);
        assert_eq!(leg_comb.meters.disk_mode, DiskShows::Free);
        assert!(!leg_comb.meters.memory);
        assert!(leg_comb.meters.cpu && leg_comb.meters.gpu && leg_comb.meters.network && leg_comb.meters.disk);

        let leg_sep = Config::parse("[bar]\norder = [\"pill\", \"disk\", \"apps\", \"status\"]\n");
        assert_eq!(leg_sep.meters.mode, MeterLayout::Separate);
        assert!(leg_sep.meters.disk && !leg_sep.meters.cpu && !leg_sep.meters.gpu && !leg_sep.meters.memory && !leg_sep.meters.network);
    }
    #[test]
    fn temperature_options_default_and_round_trip() {
        let existing = Config::parse("[meters]\ncpu = true\ngpu = true\n");
        assert_eq!(existing.meters.cpu_temp, TempShow::Panel);
        assert_eq!(existing.meters.gpu_temp, TempShow::Panel);

        let mut c = Config::default();
        c.meters.cpu_temp = TempShow::Both;
        c.meters.gpu_temp = TempShow::Off;
        let parsed = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(parsed.meters.cpu_temp, TempShow::Both);
        assert_eq!(parsed.meters.gpu_temp, TempShow::Off);
    }

    #[test]
    fn hub_120_defaults_round_trip_and_clamp() {
        // Backward compatibility with configs that predate 1.2.0 fields.
        let old = Config::parse("[bar]\nshow_files = true\nreceive_files = false\n");
        assert!(old.bar.show_converter);
        assert!(old.bar.conversion_images && old.bar.conversion_pdf && old.bar.conversion_media);
        assert!(!old.bar.conversion_open_folder);
        assert!(old.bar.preview_prefer_builtin);
        assert!(old.bar.transfer_alias.is_empty());
        assert_eq!(old.bar.halo_low_threshold, 20);
        assert_eq!(old.bar.halo_max_bar, 4);

        let mut c = Config::default();
        c.bar.order.push(Island::Convert);
        c.bar.show_converter = false;
        c.bar.conversion_images = false;
        c.bar.conversion_open_folder = true;
        c.bar.preview_prefer_builtin = false;
        c.bar.transfer_alias = "  Work\nPC\t".into();
        c.bar.halo_low_threshold = 15;
        c.bar.halo_max_bar = 6;
        c.repair();
        assert_eq!(c.bar.transfer_alias, "WorkPC");
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(saved.bar, c.bar);

        let bad = Config::parse("[bar]\nhalo_low_threshold = 99\nhalo_max_bar = 1\ntransfer_alias = \"\"\n");
        assert_eq!(bad.bar.halo_low_threshold, 20);
        assert_eq!(bad.bar.halo_max_bar, 4);
        assert!(Config::parse("[bar]\nhalo_max_bar = 99\n").bar.halo_max_bar == 4);
        let long = format!("[bar]\ntransfer_alias = \"{}\"\n", "A".repeat(80));
        assert_eq!(Config::parse(&long).bar.transfer_alias.chars().count(), 48);
    }
}
