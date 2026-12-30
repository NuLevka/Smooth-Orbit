use crate::{app::App, jobs::Msg, state::*, ui::*, views::topic};
use serde_json::{json, Value};
use smooth_core::i18n::tr;
use smooth_core::{rect, stash::StashKind};
use smooth_platform::util;
use std::{
    io::Write,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConvertTab {
    #[default]
    Format,
    Compress,
    Resize,
}

pub struct Parcel {
    pub files: Vec<String>,
    pub convert_mode: bool,
    pub generation: u64,
    pub busy: bool,
    pub page: String,
    pub note: String,
    pub peers: Vec<Value>,
    pub output: Option<String>,
    pub offset: usize,
    pub last_format: Option<String>,
    pub tab: ConvertTab,
    pub compress_by_size: bool,
    pub compress_quality: u8,
    pub compress_mb_tenths: u32,
    pub compress_max_h: u16,
    pub resize_w: u16,
    pub resize_h: u16,
    pub resize_pct: u8,
}

impl Default for Parcel {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            convert_mode: false,
            generation: 0,
            busy: false,
            page: String::new(),
            note: String::new(),
            peers: Vec::new(),
            output: None,
            offset: 0,
            last_format: None,
            tab: ConvertTab::Format,
            compress_by_size: false,
            compress_quality: 75,
            compress_mb_tenths: 80,
            compress_max_h: 0,
            resize_w: 1920,
            resize_h: 1080,
            resize_pct: 0,
        }
    }
}

fn file_ext(path: &str) -> String {
    Path::new(path)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "heic" | "png" | "webp" | "bmp" | "avif" | "tiff" | "tif" | "svg" | "ico")
}
fn is_video_ext(ext: &str) -> bool {
    matches!(ext, "mp4" | "mov" | "m4v" | "mkv" | "avi" | "webm")
}
fn has_video(files: &[String]) -> bool {
    files.iter().any(|f| is_video_ext(&file_ext(f)))
}
fn all_images(files: &[String]) -> bool {
    !files.is_empty() && files.iter().all(|f| is_image_ext(&file_ext(f)))
}
pub fn can_compress(files: &[String], bar: &smooth_core::config::Bar) -> bool {
    !files.is_empty()
        && files.iter().all(|f| {
            let ext = file_ext(f);
            (is_image_ext(&ext) && bar.conversion_images)
                || (is_video_ext(&ext) && bar.conversion_media)
                || (ext == "pdf" && bar.conversion_pdf)
        })
}
pub fn can_resize(files: &[String], bar: &smooth_core::config::Bar) -> bool {
    !files.is_empty()
        && files.iter().all(|f| {
            let ext = file_ext(f);
            (is_image_ext(&ext) && bar.conversion_images)
                || (is_video_ext(&ext) && bar.conversion_media)
        })
}
pub fn can_combine_pdf(files: &[String], bar: &smooth_core::config::Bar) -> bool {
    files.len() >= 2
        && bar.conversion_pdf
        && files.iter().all(|f| {
            let ext = file_ext(f);
            is_image_ext(&ext) || ext == "pdf"
        })
}
fn format_mb_tenths(tenths: u32) -> String {
    if tenths % 10 == 0 {
        format!("{} МБ", tenths / 10)
    } else {
        format!("{}.{} МБ", tenths / 10, tenths % 10)
    }
}
fn build_compress_op(s: &Parcel, files: &[String]) -> String {
    let mut op = if s.compress_by_size {
        let t = s.compress_mb_tenths.clamp(5, 40_000);
        if t % 10 == 0 {
            format!("compress:mb={}", t / 10)
        } else {
            format!("compress:mb={}.{}", t / 10, t % 10)
        }
    } else {
        format!("compress:q={}", s.compress_quality.clamp(15, 95))
    };
    if has_video(files) && s.compress_max_h > 0 {
        op.push_str(&format!(":h={}", s.compress_max_h));
    }
    op
}
fn build_resize_op(s: &Parcel, files: &[String]) -> String {
    if all_images(files) && s.resize_pct > 0 {
        format!("resize:pct={}", s.resize_pct.clamp(10, 200))
    } else {
        format!("resize:w={}:h={}", s.resize_w.max(16), s.resize_h.max(16))
    }
}
pub fn convert_height(s: &Parcel, bar: &smooth_core::config::Bar) -> f32 {
    if s.files.is_empty() {
        return 236.0;
    }
    if !s.page.is_empty() {
        return 286.0;
    }
    let has_tabs = can_compress(&s.files, bar) || can_resize(&s.files, bar);
    let tab_h = if has_tabs { 44.0 } else { 0.0 };
    match s.tab {
        ConvertTab::Format => {
            let fs = formats(&s.files, bar);
            let rows = fs.len().min(9).div_ceil(3).max(1) as f32;
            let grid_h = (rows * 44.0 - 6.0).min(132.0);
            let combine_h = if can_combine_pdf(&s.files, bar) { 44.0 } else { 0.0 };
            136.0 + tab_h + grid_h + combine_h + if fs.is_empty() { 44.0 } else { 0.0 }
        }
        ConvertTab::Compress => {
            let video_h = if has_video(&s.files) { 44.0 } else { 0.0 };
            304.0 + tab_h + video_h
        }
        ConvertTab::Resize => {
            let pct_h = if all_images(&s.files) { 44.0 } else { 0.0 };
            262.0 + tab_h + pct_h
        }
    }
}

fn formats(files: &[String], bar: &smooth_core::config::Bar) -> Vec<&'static str> {
    let mut list = vec![
        "jpg", "png", "webp", "pdf", "bmp", "tiff", "mp4", "webm", "gif", "mp3", "wav", "flac", "m4a",
    ];
    for path in files {
        let ext = Path::new(path)
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let options: &[&str] = match ext.as_str() {
            "jpg" | "jpeg" | "heic" | "png" | "webp" | "bmp" | "avif" | "tiff" | "tif" | "svg" | "ico" => {
                &["png", "jpg", "webp", "pdf", "bmp", "tiff"]
            }
            "mp4" | "mov" | "m4v" | "mkv" | "avi" | "webm" | "gif" => {
                &["mp4", "webm", "gif", "mp3", "wav", "flac", "m4a"]
            }
            "aac" | "flac" | "m4a" | "mp3" | "ogg" | "opus" | "wav" | "wma" => {
                &["mp3", "wav", "flac", "m4a"]
            }
            "pdf" => &["png", "jpg"],
            "docx" | "doc" | "xlsx" | "xls" | "pptx" | "ppt" => &["pdf"],
            _ => &[],
        };
        list.retain(|v| options.contains(v) && *v != ext && !(ext == "jpeg" && *v == "jpg"));
    }
    if !bar.conversion_images {
        list.retain(|f| !matches!(*f, "jpg" | "png" | "webp" | "bmp" | "tiff"));
    }
    if !bar.conversion_pdf {
        if files.iter().any(|f| f.to_ascii_lowercase().ends_with(".pdf")) {
            list.clear();
        }
        list.retain(|f| *f != "pdf");
    }
    if !bar.conversion_media {
        list.retain(|f| !matches!(*f, "mp4" | "webm" | "gif" | "mp3" | "wav" | "flac" | "m4a"));
    }
    list
}

fn job(action: &str, files: Vec<String>, peer: Option<Value>) -> Result<Value, String> {
    let (mut cmd, payload) = if action == "scan" || action == "send" {
        let dir = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("Silky");
        (Command::new(dir.join("send.exe")), json!({ "peer": peer, "files": files }))
    } else {
        let exe = crate::modules::convert_exe().ok_or_else(|| "Модуль конвертации не установлен".to_string())?;
        let mut cmd = Command::new(&exe);
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        (cmd, json!(files))
    };
    let mut child = cmd
        .arg(action)
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut w) = child.stdin.take() {
        let _ = w.write_all(payload.to_string().as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout)
        .map_err(|_| "Не удалось получить ответ от модуля".to_string())?;
    if let Some(e) = v["error"].as_str() {
        return Err(e.chars().take(110).collect());
    }
    if !out.status.success() {
        return Err("Операция не завершена".into());
    }
    Ok(v)
}

impl App {
    pub fn parcel_action(&mut self, action: String) {
        let bar = &self.st.cfg.bar;
        if !bar.localsend
            && (matches!(action.as_str(), "receive" | "scan" | "send" | "next" | "pick_send")
                || action.starts_with("peer:"))
        {
            return;
        }
        if action == "dashboard" {
            if !bar.localsend {
                return;
            }
            if self.panel() == Some(&What::Parcel) {
                self.close(true);
                return;
            }
            if !self.st.parcel.busy {
                self.st.parcel.files.clear();
                self.st.parcel.page.clear();
                self.st.parcel.note.clear();
                self.st.parcel.output = None;
                self.st.parcel.convert_mode = false;
            }
            self.open(What::Parcel, None, None);
            return;
        }
        if action == "convert_dashboard" {
            if !bar.conversion {
                return;
            }
            if self.panel() == Some(&What::Convert) {
                self.close(true);
                return;
            }
            if !self.st.parcel.busy {
                self.st.parcel.files.clear();
                self.st.parcel.page.clear();
                self.st.parcel.note.clear();
                self.st.parcel.output = None;
                self.st.parcel.convert_mode = true;
            }
            self.open(What::Convert, None, None);
            return;
        }
        if action == "receive" {
            self.set(|c| c.bar.receive_files ^= true);
            self.dirty |= topic::VIEW;
            return;
        }
        if action == "downloads" {
            if let Some(home) = std::env::var_os("USERPROFILE") {
                let folder = Path::new(&home).join("Downloads");
                let _ = std::fs::create_dir_all(&folder);
                let cfg = self.st.cfg.clone();
                let accent = self.st.pal.accent.hex();
                util::thread("downloads-open", move || crate::modules::open_folder(Some(&folder), &cfg, &accent));
            }
            return;
        }
        if matches!(action.as_str(), "pick" | "pick_send" | "pick_convert") {
            let for_convert = match action.as_str() {
                "pick_convert" => true,
                "pick_send" => false,
                _ => self.panel() == Some(&What::Convert) || !bar.localsend,
            };
            if self.st.parcel.busy {
                self.open(
                    if self.st.parcel.convert_mode {
                        What::Convert
                    } else {
                        What::Parcel
                    },
                    None,
                    None,
                );
                return;
            }
            let link = self.link.clone();
            self.close(true);
            let _ = std::thread::Builder::new()
                .name("choose-files".into())
                .spawn(move || {
                    if let Some(files) = crate::pick::parcel_files() {
                        link.send(Msg::PickedFiles(files, for_convert));
                    }
                });
            return;
        }
        if action == "send_current" {
            if !bar.localsend || self.st.parcel.busy || self.st.parcel.files.is_empty() {
                return;
            }
            self.st.parcel.convert_mode = false;
            self.st.parcel.page.clear();
            self.st.parcel.note.clear();
            self.st.parcel.output = None;
            self.open(What::Parcel, None, None);
            self.parcel_action("scan".into());
            return;
        }
        let s = &mut self.st.parcel;
        if s.busy || s.files.is_empty() {
            return;
        }
        let mut peer = None;
        let mut op = action.as_str();
        if let Some(id) = op.strip_prefix("peer:") {
            peer = id.parse::<usize>().ok().and_then(|i| s.peers.get(i)).cloned();
            if peer.is_none() {
                return;
            }
            op = "send";
        }
        match op {
            "keep" => {
                let f = s.files.clone();
                self.keep(StashKind::Files(f));
                self.close(true);
                self.say(smooth_core::APP, "Файлы в хранилище");
                return;
            }
            "home" => {
                s.page.clear();
                s.note.clear();
                s.output = None;
                if !s.convert_mode {
                    s.files.clear();
                }
                self.dirty |= topic::VIEW;
                return;
            }
            "tab:format" => { s.tab = ConvertTab::Format; self.dirty |= topic::VIEW; return; }
            "tab:compress" => {
                if can_compress(&s.files, bar) { s.tab = ConvertTab::Compress; self.dirty |= topic::VIEW; }
                return;
            }
            "tab:resize" => {
                if can_resize(&s.files, bar) { s.tab = ConvertTab::Resize; self.dirty |= topic::VIEW; }
                return;
            }
            "cmode:quality" => { s.compress_by_size = false; self.dirty |= topic::VIEW; return; }
            "cmode:size" => { s.compress_by_size = true; self.dirty |= topic::VIEW; return; }
            q if q.starts_with("cq:") => {
                match &q[3..] {
                    "-" => s.compress_quality = s.compress_quality.saturating_sub(5).max(15),
                    "+" => s.compress_quality = (s.compress_quality + 5).min(95),
                    v => if let Ok(n) = v.parse::<u8>() { s.compress_quality = n.clamp(15, 95); },
                }
                self.dirty |= topic::VIEW;
                return;
            }
            m if m.starts_with("cmb:") => {
                let step = |cur: u32, up: bool| -> u32 {
                    let delta = if cur < 20 { 5 } else if cur < 100 { 10 } else if cur < 500 { 50 } else { 100 };
                    if up { (cur + delta).min(40_000) } else { cur.saturating_sub(delta).max(5) }
                };
                match &m[4..] {
                    "-" => s.compress_mb_tenths = step(s.compress_mb_tenths, false),
                    "+" => s.compress_mb_tenths = step(s.compress_mb_tenths, true),
                    v => if let Ok(n) = v.parse::<u32>() { s.compress_mb_tenths = n.clamp(5, 40_000); },
                }
                self.dirty |= topic::VIEW;
                return;
            }
            h if h.starts_with("ch:") => {
                if let Ok(n) = h[3..].parse::<u16>() {
                    s.compress_max_h = if matches!(n, 0 | 480 | 720 | 1080) { n } else { 0 };
                    self.dirty |= topic::VIEW;
                }
                return;
            }
            r if r.starts_with("rp:") => {
                if let Some((w, h)) = r[3..].split_once('x') {
                    if let (Ok(wv), Ok(hv)) = (w.parse::<u16>(), h.parse::<u16>()) {
                        s.resize_w = wv.clamp(16, 16384);
                        s.resize_h = hv.clamp(16, 16384);
                        s.resize_pct = 0;
                        self.dirty |= topic::VIEW;
                    }
                }
                return;
            }
            p if p.starts_with("rpct:") => {
                if let Ok(n) = p[5..].parse::<u8>() {
                    s.resize_pct = if matches!(n, 0 | 25 | 50 | 75) { n } else { 0 };
                    self.dirty |= topic::VIEW;
                }
                return;
            }
            "combine" if bar.conversion && can_combine_pdf(&s.files, bar) => {
                s.convert_mode = true;
                s.note = "Объединяю в PDF…".into();
                op = "combine";
            }
            "run:compress" if bar.conversion && can_compress(&s.files, bar) => {
                s.convert_mode = true;
                let cmd = build_compress_op(s, &s.files);
                s.note = if s.compress_by_size {
                    format!("Сжимаю до {}…", format_mb_tenths(s.compress_mb_tenths))
                } else {
                    format!("Сжимаю ({}%)…", s.compress_quality)
                };
                s.busy = true;
                s.page = "busy".into();
                s.generation += 1;
                let (id, files, link) = (s.generation, s.files.clone(), self.link.clone());
                self.dirty |= topic::VIEW;
                util::thread("parcel", move || {
                    let r = job(&cmd, files, None);
                    link.send(Msg::Parcel(id, cmd, r));
                });
                return;
            }
            "run:resize" if bar.conversion && can_resize(&s.files, bar) => {
                s.convert_mode = true;
                let cmd = build_resize_op(s, &s.files);
                s.note = if all_images(&s.files) && s.resize_pct > 0 {
                    format!("Уменьшаю до {}%…", s.resize_pct)
                } else {
                    format!("Меняю размер до {}×{}…", s.resize_w, s.resize_h)
                };
                s.busy = true;
                s.page = "busy".into();
                s.generation += 1;
                let (id, files, link) = (s.generation, s.files.clone(), self.link.clone());
                self.dirty |= topic::VIEW;
                util::thread("parcel", move || {
                    let r = job(&cmd, files, None);
                    link.send(Msg::Parcel(id, cmd, r));
                });
                return;
            }
            "next" => {
                s.offset = if s.offset + 3 < s.peers.len() {
                    s.offset + 3
                } else {
                    0
                };
                self.dirty |= topic::VIEW;
                return;
            }
            "scan" => {
                s.convert_mode = false;
                s.peers.clear();
                s.offset = 0;
                s.note = "Ищу устройства в локальной сети…".into();
            }
            "send" if peer.is_some() => {
                s.convert_mode = false;
                s.note = format!(
                    "Ожидаю приёма · {}",
                    peer.as_ref().unwrap()["alias"].as_str().unwrap_or("Устройство")
                );
            }
            format if bar.conversion && formats(&s.files, bar).contains(&format) => {
                s.convert_mode = true;
                s.last_format = Some(format.to_string());
                s.note = format!("Конвертирую в {}…", format.to_uppercase());
            }
            _ => return,
        }
        s.busy = true;
        s.page = "busy".into();
        s.generation += 1;
        let (id, files, link, op) = (
            s.generation,
            s.files.clone(),
            self.link.clone(),
            op.to_string(),
        );
        self.dirty |= topic::VIEW;
        util::thread("parcel", move || {
            let r = job(&op, files, peer);
            link.send(Msg::Parcel(id, op, r));
        });
    }

    pub fn parcel_done(&mut self, id: u64, op: String, result: Result<Value, String>) {
        let visible = matches!(self.panel(), Some(What::Parcel | What::Convert));
        let open_folder = self.st.cfg.bar.conversion_open_folder;
        let s = &mut self.st.parcel;
        if s.generation != id {
            return;
        }
        s.busy = false;
        s.output = None;
        s.page = "done".into();
        let mut reveal_path = None;
        match result {
            Err(e) => {
                s.page = "error".into();
                s.note = e;
            }
            Ok(_) if op == "scan" && !self.st.cfg.bar.localsend => s.page.clear(),
            Ok(v) if op == "scan" => {
                s.peers = v["peers"].as_array().cloned().unwrap_or_default();
                s.page = "peers".into();
                s.note = "Устройства рядом".into();
            }
            Ok(_) if op == "send" => {
                s.note = format!("Отправлено файлов: {}", s.files.len());
            }
            Ok(v) => {
                s.output = v["outputs"][0].as_str().map(String::from);
                if open_folder {
                    reveal_path = s.output.clone();
                }
                let label = if op.starts_with("compress:") {
                    "Сжатие готово".to_string()
                } else if op.starts_with("resize:") {
                    "Размер изменён".to_string()
                } else if op == "combine" {
                    "PDF объединён".to_string()
                } else {
                    op.to_uppercase()
                };
                s.note = format!("{label} · сохранено рядом с оригиналом");
            }
        }
        let note = s.note.clone();
        if let Some(path) = reveal_path {
            util::thread("reveal", move || util::reveal(&path));
        }
        if !visible && op != "scan" {
            self.say(smooth_core::APP, &note);
        }
        self.dirty |= topic::VIEW;
    }
}

fn action(key: &str) -> Act {
    Act::Parcel(key.into())
}

pub fn waves_icon(ui: &Ui, r: smooth_core::Rect, receiving: bool, ink: smooth_core::color::Color) {
    let size = (r.w.min(r.h) * 0.50).clamp(15.0, 24.0);
    ui.p.svg_icon(r, size, 2.0, ink, crate::views::lucide::RADIO);
    if receiving {
        let dot_r = (size * 0.13).clamp(2.2, 2.8);
        let dx = size * 0.39;
        let dy = size * 0.36;
        ui.p.circle(r.cx() + dx, r.cy() - dy, dot_r + 1.0, ui.c.raised);
        ui.p.circle(r.cx() + dx, r.cy() - dy, dot_r, ui.c.good);
    }
}

/// Converter glyph rendered from Lucide `repeat.svg` at uniform stroke weight.
pub fn convert_icon(ui: &Ui, r: smooth_core::Rect, busy: bool, ink: smooth_core::color::Color) {
    let size = (r.w.min(r.h) * 0.48).clamp(15.0, 24.0);
    ui.p.svg_icon(r, size, 2.0, ink, crate::views::lucide::REPEAT);
    if busy {
        let dot_r = (size * 0.13).clamp(2.2, 2.8);
        let dx = size * 0.39;
        let dy = size * 0.36;
        ui.p.circle(r.cx() + dx, r.cy() - dy, dot_r + 1.0, ui.c.raised);
        ui.p.circle(r.cx() + dx, r.cy() - dy, dot_r, ui.c.good);
    }
}

fn file_header(ui: &mut Ui, a: &mut smooth_core::Rect, files: &[String], subtitle: &str, settings_page: Page) {
    let c = ui.c;
    let mut h = a.cut_top(42.0);
    ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(settings_page))).tip = Some(tr("Settings").into());
    let name = files
        .first()
        .and_then(|f| Path::new(f).file_name())
        .unwrap_or_default()
        .to_string_lossy();
    let title = if files.len() > 1 {
        format!("Файлов: {}  ·  {}", files.len(), name)
    } else {
        name.into_owned()
    };
    let icon = h.cut_left(42.0).center(38.0, 38.0);
    ui.p.fill(icon, 12.0, c.accent.alpha(0.16));
    ui.p.icon(g::FOLDER, icon, 18.0, c.accent);
    h.cut_left(10.0);
    ui.text(&title, h.cut_top(22.0), 14.0, 600, c.text);
    ui.text(subtitle, h, 11.5, 400, c.dim);
}

/// File transfer widget (`What::Parcel`, linked to `Island::Files`).
/// No redundant Downloads button — Downloads stays accessible from Settings → Modules → File transfer.
pub fn draw(ui: &mut Ui) {
    let (s, c) = (&ui.st.parcel, ui.c);
    let mut a = ui.p.area().inset(18.0, 16.0);
    if s.files.is_empty() {
        let mut h = a.cut_top(42.0);
        ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
        ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Transfer))).tip = Some(tr("Settings").into());
        let on = ui.st.cfg.bar.receive_files;
        let logo = h.cut_left(42.);
        ui.p.fill(logo, 14., c.accent);
        waves_icon(ui, logo, false, smooth_core::color::rgb(0xffffff));
        h.cut_left(12.);
        ui.text(tr("File transfer"), h.cut_top(23.), 18., 600, c.text);
        ui.text(tr("Local network · Orbit Transfer"), h, 12., 400, c.dim);
        a.cut_top(16.);
        let row = a.cut_top(68.);
        ui.card(row);
        let mut label = row.inset(14., 11.);
        label.cut_right(58.);
        ui.text(tr("PC visibility"), label.cut_top(24.), 14., 600, c.text);
        let alias = if !ui.st.cfg.bar.transfer_alias.is_empty() {
            ui.st.cfg.bar.transfer_alias.clone()
        } else {
            std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Orbit PC".into())
        };
        let hint = if on {
            format!("{alias} · {}", tr("Ask before saving"))
        } else {
            tr("Receiving off").into()
        };
        ui.text(&hint, label, 12., 400, c.dim);
        ui.toggle(row, 14., 12., on, tr("PC visibility"), action("receive"));
        a.cut_top(14.);
        ui.button(
            a.cut_top(44.),
            Some(g::CAST),
            tr("Send files"),
            Kind::Primary,
            action("pick_send"),
        );
        a.cut_top(12.);
        ui.center(
            tr("Drop files on the icon to send quickly"),
            a.cut_top(20.),
            11.5,
            400,
            c.faint,
        );
        return;
    }

    file_header(
        ui,
        &mut a,
        &s.files,
        match s.page.as_str() {
            "peers" => tr("File transfer"),
            _ => smooth_core::APP,
        },
        Page::Transfer,
    );
    a.cut_top(14.0);
    if s.page == "peers" {
        let mut row = a.cut_top(30.0);
        ui.button(row.cut_right(90.0), None, "Обновить", Kind::Normal, action("scan"));
        if s.peers.len() > 3 {
            ui.button(row.cut_right(68.0), None, "Ещё", Kind::Quiet, action("next"));
        }
        ui.text("Устройства рядом", row, 13.0, 600, c.dim);
        a.cut_top(6.0);
        if s.peers.is_empty() {
            ui.center(
                "Открой приём на телефоне или другом ПК",
                a.cut_top(58.0),
                13.5,
                600,
                c.text,
            );
            ui.center(
                "Проверь Wi-Fi и доступ к локальной сети",
                a.cut_top(24.0),
                12.0,
                400,
                c.dim,
            );
        }
        for (i, p) in s.peers.iter().enumerate().skip(s.offset).take(3) {
            let mut r = a.cut_top(46.0).inset(0.0, 2.0);
            let name = p["alias"].as_str().unwrap_or("Устройство");
            ui.card(r);
            ui.spot(r, name, 12.0, action(&format!("peer:{i}")));
            ui.p.icon(
                if p["deviceType"] == "mobile" {
                    '\u{E8EA}'
                } else {
                    g::SCREEN
                },
                r.cut_left(44.0),
                17.0,
                c.accent,
            );
            ui.p.icon(g::RIGHT, r.cut_right(32.0), 12.0, c.dim);
            ui.right(
                p["ip"].as_str().unwrap_or(""),
                r.cut_right(116.0),
                11.5,
                400,
                c.dim,
            );
            ui.text(name, r, 13.5, 600, c.text);
        }
        let mut foot = a.cut_bottom(32.0);
        let back_w = (foot.w - 8.0) * 0.5;
        ui.button(foot.cut_left(back_w), Some(g::BACK), "Назад", Kind::Quiet, action("home"));
        foot.cut_left(8.0);
        ui.button(foot, Some(g::STASH), "Отложить", Kind::Normal, action("keep"));
    } else if !s.page.is_empty() {
        let r = a.cut_top(76.0);
        ui.p.icon(
            if s.busy {
                g::BOLT
            } else if s.page == "error" {
                g::CLOSE
            } else {
                g::CHECK
            },
            r,
            28.0,
            c.accent,
        );
        ui.center(&s.note, a.cut_top(56.0), 13.0, 600, c.text);
        if !s.busy {
            ui.button(a.cut_bottom(32.0), Some(g::BACK), "К передаче", Kind::Quiet, action("home"));
        }
    } else {
        ui.center(
            "Выбери устройство в локальной сети или отложи файлы",
            a.cut_top(54.0),
            13.0,
            400,
            c.dim,
        );
        let mut row = a.cut_bottom(68.0);
        let left = row.cut_left((row.w - 9.0) * 0.56);
        row.cut_left(9.0);
        for (r, gl, label, sub, key) in [
            (left, g::CAST, tr("File transfer"), "Выбрать устройство", "scan"),
            (row, g::STASH, "Отложить", "В хранилище", "keep"),
        ] {
            ui.p.fill(r, 16.0, if key == "scan" { c.accent.alpha(0.18) } else { c.card });
            ui.spot(r, label, 16.0, action(key));
            let mut t = r;
            ui.p.icon(gl, t.cut_left(44.0), 19.0, if key == "scan" { c.accent } else { c.dim });
            t.cut_top(13.0);
            ui.text(label, t.cut_top(23.0), 13.5, 600, c.text);
            ui.text(sub, t.cut_top(18.0), 11.0, 400, c.dim);
        }
    }
}

/// Standalone converter widget (`What::Convert`, linked to `Island::Convert`).
pub fn draw_convert(ui: &mut Ui) {
    let (s, c) = (&ui.st.parcel, ui.c);
    let bar = &ui.st.cfg.bar;
    let mut a = ui.p.area().inset(18.0, 16.0);
    if s.files.is_empty() {
        let mut h = a.cut_top(42.0);
        ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
        ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Convert))).tip = Some(tr("Settings").into());
        let logo = h.cut_left(42.0);
        ui.p.fill(logo, 14.0, c.accent);
        convert_icon(ui, logo, false, smooth_core::color::rgb(0xffffff));
        h.cut_left(12.0);
        ui.text(tr("Converter"), h.cut_top(23.0), 18.0, 600, c.text);
        let sub = if !bar.conversion_images && !bar.conversion_pdf && !bar.conversion_media {
            tr("All groups are disabled")
        } else {
            tr("Drop files or choose from PC")
        };
        ui.text(sub, h, 12.0, 400, c.dim);
        a.cut_top(16.0);
        let chip_row = a.cut_top(30.0);
        let mut chips = Vec::new();
        if bar.conversion_images {
            chips.push(tr("Photos"));
        }
        if bar.conversion_pdf {
            chips.push("PDF");
        }
        if bar.conversion_media {
            chips.push("Видео/аудио");
        }
        if bar.conversion_images || bar.conversion_pdf || bar.conversion_media {
            chips.push("Сжатие");
        }
        if bar.conversion_images || bar.conversion_media {
            chips.push("Размер");
        }
        if chips.is_empty() {
            ui.center(
                tr("Enable format groups in converter settings"),
                chip_row,
                12.0,
                400,
                c.dim,
            );
        } else {
            let mut x = chip_row.x;
            for label in chips {
                let w = ui.p.measure(label, 11.0, 600).ceil() + 18.0;
                if x + w > chip_row.x + chip_row.w + 1.0 {
                    break;
                }
                let pill = rect(x, chip_row.y + 1.0, w, 28.0);
                ui.p.fill(pill, 9.0, c.card);
                ui.p.stroke(pill, 9.0, 1.0, c.line);
                ui.center(label, pill, 11.0, 600, c.dim);
                x += w + 6.0;
            }
        }
        a.cut_top(14.0);
        ui.button(
            a.cut_top(44.0),
            Some(g::FOLDER),
            tr("Choose files"),
            Kind::Primary,
            action("pick_convert"),
        );
        a.cut_top(12.0);
        ui.center(
            tr("Output is saved next to the original file"),
            a.cut_top(20.0),
            11.5,
            400,
            c.faint,
        );
        return;
    }

    let subtitle = match s.tab {
        ConvertTab::Format => tr("Choose target format"),
        ConvertTab::Compress => "Качество или целевой размер файла",
        ConvertTab::Resize => "Пресеты разрешения или масштаб",
    };
    file_header(ui, &mut a, &s.files, subtitle, Page::Convert);
    a.cut_top(10.0);
    if !s.page.is_empty() {
        let r = a.cut_top(76.0);
        ui.p.icon(
            if s.busy {
                g::BOLT
            } else if s.page == "error" {
                g::CLOSE
            } else {
                g::CHECK
            },
            r,
            28.0,
            c.accent,
        );
        ui.center(&s.note, a.cut_top(52.0), 13.0, 600, c.text);
        if let Some(path) = &s.output {
            ui.button(
                a.cut_top(36.0),
                Some(g::FOLDER),
                "Показать результат",
                Kind::Primary,
                Act::Reveal(path.clone()),
            );
        }
        if !s.busy {
            let mut foot = a.cut_bottom(32.0);
            let half = (foot.w - 8.0) * 0.5;
            ui.button(foot.cut_left(half), Some(g::BACK), tr("Another format"), Kind::Quiet, action("home"));
            foot.cut_left(8.0);
            ui.button(foot, None, tr("Other files"), Kind::Normal, action("pick_convert"));
        }
        return;
    }

    let allow_compress = can_compress(&s.files, bar);
    let allow_resize = can_resize(&s.files, bar);
    let active_tab = match s.tab {
        ConvertTab::Compress if allow_compress => ConvertTab::Compress,
        ConvertTab::Resize if allow_resize => ConvertTab::Resize,
        _ => ConvertTab::Format,
    };

    if allow_compress || allow_resize {
        let mut tabs: Vec<(&str, &str, ConvertTab)> = vec![("Формат", "tab:format", ConvertTab::Format)];
        if allow_compress {
            tabs.push(("Сжать", "tab:compress", ConvertTab::Compress));
        }
        if allow_resize {
            tabs.push(("Размер", "tab:resize", ConvertTab::Resize));
        }
        let bar_r = a.cut_top(34.0);
        ui.p.fill(bar_r, 11.0, c.track);
        let tw = (bar_r.w - 6.0) / tabs.len() as f32;
        for (i, (label, act, tab)) in tabs.iter().enumerate() {
            let r = rect(bar_r.x + 3.0 + i as f32 * tw, bar_r.y + 3.0, tw, bar_r.h - 6.0);
            let on = active_tab == *tab;
            if on {
                ui.p.fill(r, 8.5, c.accent);
            }
            ui.spot(r, act, 8.5, action(act));
            ui.center(label, r, 12.0, 600, if on { smooth_core::color::rgb(0xffffff) } else { c.dim });
        }
        a.cut_top(10.0);
    }

    let chip_pill = |ui: &mut Ui, r: smooth_core::Rect, label: &str, on: bool, act: &str| {
        ui.p.fill(r, 10.0, if on { c.accent.alpha(0.18) } else { c.track });
        if on {
            ui.p.stroke(r, 10.0, 1.0, c.accent.alpha(0.65));
        }
        ui.spot(r, act, 10.0, action(act));
        ui.center(label, r, 12.0, 600, if on { c.accent } else { c.text });
    };

    match active_tab {
        ConvertTab::Format => {
            let fs = formats(&s.files, bar);
            let rows_needed = fs.len().min(9).div_ceil(3).max(1) as f32;
            let grid_h = (rows_needed * 44.0 - 6.0).min(132.0);
            let grid = a.cut_top(grid_h);
            if fs.is_empty() {
                ui.center(tr("No enabled formats for these files"), grid.inset(0.0, 6.0), 12.5, 400, c.dim);
                a.cut_top(8.0);
                ui.button(
                    a.cut_top(36.0),
                    Some(g::SETTINGS),
                    tr("Converter settings"),
                    Kind::Normal,
                    Act::Open(What::Settings(Page::Convert)),
                );
            } else {
                let w = (grid.w - 16.0) / 3.0;
                for (i, k) in fs.iter().take(9).enumerate() {
                    let r = rect(
                        grid.x + (i % 3) as f32 * (w + 8.0),
                        grid.y + (i / 3) as f32 * 44.0,
                        w,
                        38.0,
                    );
                    let is_last = s.last_format.as_deref() == Some(*k);
                    ui.p.fill(r, 12.0, if is_last { c.accent.alpha(0.14) } else { c.track });
                    if is_last {
                        ui.p.stroke(r, 12.0, 1.0, c.accent.alpha(0.55));
                    }
                    ui.spot(r, k, 12.0, action(k));
                    ui.center(&k.to_uppercase(), r, 13.0, 600, if is_last { c.accent } else { c.text });
                }
            }
            if can_combine_pdf(&s.files, bar) {
                a.cut_top(8.0);
                ui.button(a.cut_top(36.0), Some(g::FOLDER), "Объединить в один PDF", Kind::Normal, action("combine"));
            }
        }
        ConvertTab::Compress => {
            let mode_r = a.cut_top(32.0);
            ui.p.fill(mode_r, 10.0, c.track);
            let half = (mode_r.w - 6.0) * 0.5;
            for (i, (label, act, on)) in [
                ("По качеству", "cmode:quality", !s.compress_by_size),
                ("Целевой размер (МБ)", "cmode:size", s.compress_by_size),
            ].into_iter().enumerate() {
                let r = rect(mode_r.x + 3.0 + i as f32 * half, mode_r.y + 3.0, half, mode_r.h - 6.0);
                if on { ui.p.fill(r, 8.0, c.card); }
                ui.spot(r, act, 8.0, action(act));
                ui.center(label, r, 11.5, 600, if on { c.text } else { c.dim });
            }
            a.cut_top(10.0);

            if !s.compress_by_size {
                let row = a.cut_top(34.0);
                let pw = (row.w - 18.0) / 4.0;
                for (i, q) in [90u8, 75, 55, 35].into_iter().enumerate() {
                    let r = rect(row.x + i as f32 * (pw + 6.0), row.y, pw, 34.0);
                    let lbl = format!("{q}%");
                    let act = format!("cq:{q}");
                    chip_pill(ui, r, &lbl, s.compress_quality == q, &act);
                }
                a.cut_top(8.0);
                let mut step = a.cut_top(34.0);
                let minus = step.cut_left(44.0);
                let plus = step.cut_right(44.0);
                chip_pill(ui, minus, "−", false, "cq:-");
                chip_pill(ui, plus, "+", false, "cq:+");
                let mid = format!("Качество: {}%", s.compress_quality);
                ui.center(&mid, step, 13.0, 600, c.text);
            } else {
                let row = a.cut_top(34.0);
                let presets = [(10u32, "1 МБ"), (20, "2 МБ"), (80, "8 МБ"), (250, "25 МБ"), (500, "50 МБ")];
                let pw = (row.w - 24.0) / 5.0;
                for (i, (t, lbl)) in presets.into_iter().enumerate() {
                    let r = rect(row.x + i as f32 * (pw + 6.0), row.y, pw, 34.0);
                    let act = format!("cmb:{t}");
                    chip_pill(ui, r, lbl, s.compress_mb_tenths == t, &act);
                }
                a.cut_top(8.0);
                let mut step = a.cut_top(34.0);
                let minus = step.cut_left(44.0);
                let plus = step.cut_right(44.0);
                chip_pill(ui, minus, "−", false, "cmb:-");
                chip_pill(ui, plus, "+", false, "cmb:+");
                let mid = format!("Не больше: {}", format_mb_tenths(s.compress_mb_tenths));
                ui.center(&mid, step, 13.0, 600, c.text);
            }

            if has_video(&s.files) {
                a.cut_top(8.0);
                let vrow = a.cut_top(34.0);
                let opts = [(0u16, "Исходное"), (1080, "1080p"), (720, "720p"), (480, "480p")];
                let pw = (vrow.w - 18.0) / 4.0;
                for (i, (hval, lbl)) in opts.into_iter().enumerate() {
                    let r = rect(vrow.x + i as f32 * (pw + 6.0), vrow.y, pw, 34.0);
                    let act = format!("ch:{hval}");
                    chip_pill(ui, r, lbl, s.compress_max_h == hval, &act);
                }
            }

            a.cut_top(10.0);
            let cta = if s.compress_by_size {
                format!("Сжать до {}", format_mb_tenths(s.compress_mb_tenths))
            } else {
                format!("Сжать ({}%)", s.compress_quality)
            };
            ui.button(a.cut_top(40.0), Some(g::BOLT), &cta, Kind::Primary, action("run:compress"));
        }
        ConvertTab::Resize => {
            let grid = a.cut_top(76.0);
            let presets: [(u16, u16, &str); 6] = [
                (3840, 2160, "4K"),
                (1920, 1080, "1080p"),
                (1280, 720, "720p"),
                (854, 480, "480p"),
                (1080, 1080, "1080×1080"),
                (1200, 1200, "1200×1200"),
            ];
            let pw = (grid.w - 12.0) / 3.0;
            for (i, (wv, hv, lbl)) in presets.into_iter().enumerate() {
                let r = rect(
                    grid.x + (i % 3) as f32 * (pw + 6.0),
                    grid.y + (i / 3) as f32 * 40.0,
                    pw,
                    34.0,
                );
                let on = s.resize_pct == 0 && s.resize_w == wv && s.resize_h == hv;
                let act = format!("rp:{wv}x{hv}");
                chip_pill(ui, r, lbl, on, &act);
            }

            if all_images(&s.files) {
                a.cut_top(8.0);
                let prow = a.cut_top(34.0);
                let pw = (prow.w - 12.0) / 3.0;
                for (i, p) in [75u8, 50, 25].into_iter().enumerate() {
                    let r = rect(prow.x + i as f32 * (pw + 6.0), prow.y, pw, 34.0);
                    let lbl = format!("{p}% от исходного");
                    let act = format!("rpct:{p}");
                    chip_pill(ui, r, &lbl, s.resize_pct == p, &act);
                }
            }

            a.cut_top(10.0);
            let cta = if all_images(&s.files) && s.resize_pct > 0 {
                format!("Уменьшить до {}%", s.resize_pct)
            } else {
                format!("Изменить до {}×{}", s.resize_w, s.resize_h)
            };
            ui.button(a.cut_top(40.0), Some(g::BOLT), &cta, Kind::Primary, action("run:resize"));
        }
    }

    let mut foot = a.cut_bottom(36.0);
    if bar.localsend {
        let w_left = (foot.w - 16.0) * 0.36;
        let w_mid = (foot.w - 16.0) * 0.35;
        ui.button(foot.cut_left(w_left), None, tr("Other files"), Kind::Normal, action("pick_convert"));
        foot.cut_left(8.0);
        ui.button(foot.cut_left(w_mid), None, tr("Send instead"), Kind::Normal, action("send_current"));
        foot.cut_left(8.0);
        ui.button(foot, None, tr("To stash"), Kind::Quiet, action("keep"));
    } else {
        let half = (foot.w - 8.0) * 0.5;
        ui.button(foot.cut_left(half), None, tr("Other files"), Kind::Normal, action("pick_convert"));
        foot.cut_left(8.0);
        ui.button(foot, Some(g::STASH), "Отложить", Kind::Quiet, action("keep"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_respect_all_three_group_toggles() {
        let mut bar = smooth_core::config::Bar::default();
        let img = vec!["photo.png".to_string()];
        let vid = vec!["clip.mp4".to_string()];
        let pdf = vec!["doc.pdf".to_string()];

        assert!(formats(&img, &bar).contains(&"jpg"));
        assert!(formats(&img, &bar).contains(&"pdf"));
        bar.conversion_images = false;
        assert_eq!(formats(&img, &bar), vec!["pdf"]);
        assert!(formats(&pdf, &bar).is_empty());

        bar.conversion_images = true;
        bar.conversion_pdf = false;
        assert!(!formats(&img, &bar).contains(&"pdf"));
        assert!(formats(&pdf, &bar).is_empty());

        bar.conversion_media = false;
        assert!(formats(&vid, &bar).is_empty());

        bar.conversion_media = true;
        assert!(formats(&vid, &bar).contains(&"mp3"));
        assert!(formats(&vid, &bar).contains(&"flac"));
        assert!(formats(&vid, &bar).contains(&"gif"));
    }

    #[test]
    fn compress_resize_and_combine_capabilities_and_commands() {
        let bar = smooth_core::config::Bar::default();
        let img = vec!["photo.png".to_string()];
        let imgs = vec!["a.png".to_string(), "b.jpg".to_string()];
        let vid = vec!["clip.mp4".to_string()];
        let pdf = vec!["doc.pdf".to_string()];
        let aud = vec!["track.mp3".to_string()];

        assert!(can_compress(&img, &bar));
        assert!(can_compress(&vid, &bar));
        assert!(can_compress(&pdf, &bar));
        assert!(!can_compress(&aud, &bar));

        assert!(can_resize(&img, &bar));
        assert!(can_resize(&vid, &bar));
        assert!(!can_resize(&pdf, &bar));
        assert!(!can_resize(&aud, &bar));

        assert!(!can_combine_pdf(&img, &bar));
        assert!(can_combine_pdf(&imgs, &bar));
        assert!(can_combine_pdf(&["a.png".into(), "b.pdf".into()], &bar));
        assert!(!can_combine_pdf(&vid, &bar));

        let mut p = Parcel::default();
        p.compress_quality = 60;
        p.compress_max_h = 720;
        assert_eq!(build_compress_op(&p, &vid), "compress:q=60:h=720");
        assert_eq!(build_compress_op(&p, &img), "compress:q=60");
        p.compress_by_size = true;
        p.compress_mb_tenths = 80;
        assert_eq!(build_compress_op(&p, &img), "compress:mb=8");
        p.compress_mb_tenths = 25;
        assert_eq!(build_compress_op(&p, &vid), "compress:mb=2.5:h=720");

        assert_eq!(build_resize_op(&p, &vid), "resize:w=1920:h=1080");
        p.resize_pct = 50;
        assert_eq!(build_resize_op(&p, &img), "resize:pct=50");
        assert_eq!(build_resize_op(&p, &vid), "resize:w=1920:h=1080");
    }
}
