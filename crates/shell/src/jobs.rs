//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    Restarted(String,Result<(), &'static str>),
    Vpn(crate::incy::Vpn,Option<&'static str>),
    HaloRefresh(crate::devices::Cells,bool),
    Halo(crate::devices::Cells),
    Servers(Option<crate::devices::Servers>),
    SyncDone(i32),
    Accent(String),
    PickedFiles(Vec<String>, bool),
    Parcel(u64,String,Result<serde_json::Value,String>),
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    InUse(os::privacy::InUse),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(String, Vec<os::files::Hit>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found, smooth_core::usage::History),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
    UpdateState(crate::updater::UpdateState),
    UpdateProgress(u8),
    ModuleProgress(crate::modules::ModulePack, u8),
    ModuleStage(crate::modules::ModulePack, bool),
    ModuleDone(crate::modules::ModulePack, Option<crate::state::Page>, bool, Result<(), String>),
    OrbitToolDone(&'static str),
    OcrDone(Result<String, String>),
    FilesDefaultFailed(bool),
    Toast(String, String),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<String>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<String>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok(key) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String) {
        let _ = self.0.send(key);
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(0, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_dib(p, &from),
                os::clipboard::Clip::Png(b) => keep_png(b, &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// Tracks screenshot/image files still being flushed to disk so readers wait only if needed.
static SAVING: LazyLock<(Mutex<HashSet<PathBuf>>, Condvar)> = LazyLock::new(|| (Mutex::new(HashSet::new()), Condvar::new()));

pub fn wait_saved(path: &std::path::Path) {
    let (lock, cvar) = &*SAVING;
    let Ok(mut set) = lock.lock() else { return };
    if !set.contains(path) {
        return;
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while set.contains(path) {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else { break };
        let Ok((next, res)) = cvar.wait_timeout(set, left) else { break };
        set = next;
        if res.timed_out() {
            break;
        }
    }
}

fn finish_saved(path: &std::path::Path) {
    let (lock, cvar) = &*SAVING;
    if let Ok(mut set) = lock.lock() {
        set.remove(path);
        cvar.notify_all();
    }
}

fn begin_save(path: &std::path::Path) {
    let (lock, _) = &*SAVING;
    if let Ok(mut set) = lock.lock() {
        set.insert(path.to_path_buf());
    }
}

fn stash_path(sum: u64, shot: bool) -> Option<(PathBuf, bool)> {
    let dir = data_dir().join("stash");
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    if let Some(p) = Some(old).filter(|o| o.exists()).or_else(there) {
        return Some((p, false));
    }
    std::fs::create_dir_all(&own).ok()?;
    let what = if shot { tr("Screenshot") } else { tr("Picture") };
    Some((own.join(format!("{what} {}.png", date::stamp(os::util::local_now()))), true))
}

fn hash_bytes(bytes: &[u8], seed: u64) -> u64 {
    bytes.as_chunks::<8>().0.iter().fold(seed, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95))
}

/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;

/// Decode a clipboard PNG directly to preview scale via WIC and persist the full PNG asynchronously.
fn keep_png(bytes: Vec<u8>, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let (w, h, small) = os::image::decode_preview(&bytes, BIG).ok()?;
    let sum = hash_bytes(&bytes, w as u64 * 31 + h as u64);
    let (path, needs_write) = stash_path(sum, shot)?;
    let len = if needs_write {
        let len = bytes.len() as u64;
        let out_path = path.clone();
        begin_save(&out_path);
        thread("stash-save", move || {
            let _ = smooth_core::store::write_atomic(&out_path, &bytes);
            finish_saved(&out_path);
        });
        len
    } else {
        path.metadata().map_or(bytes.len() as u64, |m| m.len())
    };
    Some(Copied {
        picture: Some(Picture { w, h, bytes: len, shot }),
        small: shot.then_some(small),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

/// Scale a clipboard DIB natively via WIC and encode/persist the full PNG asynchronously.
fn keep_dib(p: Pixels, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let (w, h) = (p.w, p.h);
    let sum = hash_bytes(&p.bgra, w as u64 * 31 + h as u64);
    let (path, needs_write) = stash_path(sum, shot)?;
    let small = shot.then(|| {
        os::image::scale(&p, BIG).unwrap_or_else(|_| {
            let k = (BIG as f32 / w.max(h) as f32).min(1.0);
            p.shrink((w as f32 * k) as u32, (h as f32 * k) as u32)
        })
    });
    let len = if needs_write {
        let est = (p.bgra.len() / 3) as u64;
        let out_path = path.clone();
        begin_save(&out_path);
        thread("stash-save", move || {
            let _ = os::image::save_png_atomic(&out_path, &p);
            finish_saved(&out_path);
        });
        est
    } else {
        path.metadata().map_or(0, |m| m.len())
    };
    Some(Copied {
        picture: Some(Picture { w, h, bytes: len, shot }),
        small,
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<Option<bool>> {
    let (tx, rx) = channel::<Option<bool>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut top) = rx.recv() {
            while let Ok(t) = rx.try_recv() {
                top = t;
            }
            let mut now = s.sample();
            s.engine_sample(&mut now,top==Some(false));
            link.send(Msg::Stats(now, top.map(|m| s.top(if m {6}else{usize::MAX}, m))));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Steam puts shortcuts of its own into the Start menu.
            if !v.iter().any(|a| a.name == g.name) {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String, everything: bool) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        if !current(){ return; }
        if let Some(hits) = everything.then(|| os::everything::search(&query, MAX)).flatten() {
            if current(){link.send(Msg::Files(query, hits));}
            return;
        }
        if !current(){return;}
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len());
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
pub fn towns(link: &Link, name: &str) {
    let lang = if smooth_core::i18n::russian() { "ru" } else { "en" };
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => std::fs::read_to_string(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// Whether Claude Code is present on this PC.
    pub claude: bool,
    /// Whether Codex is present on this PC.
    pub codex: bool,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
pub fn limits(link: &Link, cfg: &smooth_core::config::Ai) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let f = claude_file();
        let mut all: Vec<Plan> = std::fs::read_to_string(&f).ok().and_then(|t| usage::claude(&t, age(&f)?)).into_iter().collect();
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
        let claude_installed = f.exists() || home.as_ref().is_some_and(|h| h.join(".claude").is_dir());
        let codex_bin = codex_cli_exe();
        let has_codex_bridge = cfg.sources.iter().any(|s| is_codex_bridge(s));
        let codex_installed = codex_bin.is_some() || has_codex_bridge || home.as_ref().is_some_and(|h| h.join(".codex").is_dir());
        let mut found = Found { t3: files.map(|_| t3.len()), claude: claude_installed, codex: codex_installed, own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let mut own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            if is_codex_bridge(s) {
                if !cfg.codex {
                    own.clear();
                } else {
                    for p in &mut own {
                        usage::normalize_provider_id(p, s);
                    }
                }
            } else if is_agy_bridge(s) {
                if cfg.antigravity == Some(false) {
                    own.clear();
                } else {
                    for p in &mut own {
                        usage::normalize_provider_id(p, s);
                    }
                }
            }
            found.own.push(own.len());
            all.extend(own);
        }
        if cfg.codex {
            let fresh_bridge = all.iter().any(|p| p.id == "codex" && os::util::now() - p.seen < 240);
            if !fresh_bridge {
                all.extend(codex_live_or_sessions(codex_bin.as_deref()));
            }
        }
        let agy_on = cfg.antigravity.unwrap_or_else(|| cfg.sources.iter().any(|s| is_agy_bridge(s)));
        if agy_on && !all.iter().any(|p| p.maker == "Antigravity" && p.name == "Gemini") {
            all.extend(agy_limits().unwrap_or_default());
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            _ => 2 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        let history = if cfg.history { crate::ai_history::collect() } else { Default::default() };
        link.send(Msg::Limits(all, found, history));
    });
}
fn is_codex_bridge(s: &str) -> bool {
    s.to_ascii_lowercase().replace('\\', "/").ends_with("/smoothcodex/limits.json")
}
fn is_agy_bridge(s: &str) -> bool {
    s.to_ascii_lowercase().replace('\\', "/").ends_with("/smoothantigravity/limits.json")
}
fn codex_cli_exe() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"OpenAI\Codex\bin");
    let mut found: Vec<_> = std::fs::read_dir(base)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("codex.exe"))
        .filter(|p| p.is_file())
        .filter_map(|p| Some((age(&p)?, p)))
        .collect();
    found.sort_by_key(|x| std::cmp::Reverse(x.0));
    found.into_iter().next().map(|x| x.1)
}
fn codex_app_server(cli: &std::path::Path) -> Option<Plan> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    static KEPT: Mutex<Option<(Instant, Option<Plan>)>> = Mutex::new(None);
    {
        let kept = KEPT.lock().unwrap();
        if let Some((at, plan)) = kept.as_ref() {
            if at.elapsed() < Duration::from_secs(240) {
                return plan.clone();
            }
        }
    }
    let mut child = Command::new(cli)
        .arg("app-server")
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let _ = writeln!(stdin, r#"{{"method":"initialize","id":1,"params":{{"clientInfo":{{"name":"smooth_limits","version":"1.0.0"}}}}}}"#);
    let _ = stdin.flush();
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut result = None;
    while Instant::now() < deadline {
        let wait = deadline.saturating_duration_since(Instant::now());
        let Ok(line) = rx.recv_timeout(wait) else { break };
        if line.contains("\"id\":1") || line.contains("\"id\": 1") {
            let _ = writeln!(stdin, r#"{{"method":"initialized"}}"#);
            let _ = writeln!(stdin, r#"{{"method":"account/rateLimits/read","id":2,"params":{{}}}}"#);
            let _ = stdin.flush();
        } else if line.contains("\"id\":2") || line.contains("\"id\": 2") {
            result = usage::codex_rpc(&line, os::util::now());
            break;
        }
    }
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    let _ = reader.join();
    *KEPT.lock().unwrap() = Some((Instant::now(), result.clone()));
    result
}
fn codex_live_or_sessions(cli: Option<&std::path::Path>) -> Option<Plan> {
    if let Some(p) = cli.and_then(codex_app_server) {
        return Some(p);
    }
    codex()
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
fn agy_limits() -> Option<Vec<Plan>> {
    use std::{io::Read,process::{Command,Stdio},os::windows::process::CommandExt};
    let path=PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("agy/bin/agy.exe");
    if !path.is_file(){return None}
    let mut child=Command::new(path).args(["usage","--json"]).creation_flags(0x08000000)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let out=child.stdout.take()?;
    let reader=std::thread::spawn(move|| {
        let mut text=String::new();
        out.take(1<<20).read_to_string(&mut text).ok()?;
        Some(text)
    });
    let deadline=Instant::now()+Duration::from_secs(10);
    loop {
        match child.try_wait(){
            Ok(Some(s)) if s.success()=>break,
            Ok(None) if Instant::now()<deadline=>std::thread::sleep(Duration::from_millis(100)),
            _=>{let _=child.kill();let _=child.wait();return None}
        }
    }
    Some(usage::gravity(&reader.join().ok()??,os::util::now()))
}

fn codex() -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    let root = PathBuf::from(std::env::var_os("USERPROFILE")?).join(r".codex\sessions");
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(12);
    type Seen = Vec<(PathBuf, u64)>;
    static KEPT: Mutex<Option<(Seen, Option<Plan>)>> = Mutex::new(None);
    let seen: Seen = files.iter().map(|(_, f)| (f.clone(), f.metadata().map_or(0, |m| m.len()))).collect();
    if let Some((_, plan)) = KEPT.lock().unwrap().as_ref().filter(|k| k.0 == seen) {
        return plan.clone();
    }
    let plan = usage::newest_codex(&files, |f| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.take(512 << 10).read_to_end(&mut b).ok()?;
        Some(b)
    });
    *KEPT.lock().unwrap() = Some((seen, plan.clone()));
    plan
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_saved_returns_immediately_and_unblocks_on_finish() {
        let p = PathBuf::from("nonexistent-stash-test-fast.png");
        let t0 = Instant::now();
        wait_saved(&p);
        assert!(t0.elapsed() < Duration::from_millis(200));

        let p2 = PathBuf::from("nonexistent-stash-test-sync.png");
        begin_save(&p2);
        let p2_bg = p2.clone();
        let h = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            finish_saved(&p2_bg);
        });
        wait_saved(&p2);
        h.join().unwrap();
        assert!(!SAVING.0.lock().unwrap().contains(&p2));
    }
}
