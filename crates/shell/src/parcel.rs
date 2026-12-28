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

#[derive(Default)]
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
    let dir = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("Silky");
    let (mut cmd, payload) = if action == "scan" || action == "send" {
        (Command::new(dir.join("send.exe")), json!({ "peer": peer, "files": files }))
    } else {
        let mut cmd = Command::new(dir.join("Silky.exe"));
        cmd.current_dir(&dir);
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
                let _ = Command::new("explorer.exe").arg(folder).spawn();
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
                    peer.as_ref().unwrap()["alias"].as_str().unwrap_or("LocalSend")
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
                s.note = format!("{} · сохранено рядом с оригиналом", op.to_uppercase());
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
    let c = ui.c;
    let (x, y) = (r.cx(), r.cy() - 0.7);
    for radius in [4.5, 8., 11.5] {
        ui.p.arc(x, y, radius, 1.55, 0.61, 1.39, ink);
    }
    ui.p.circle(x, y, 1.6, ink);
    if receiving {
        ui.p.circle(x + 10., y - 9., 3.2, c.good);
    }
    for i in 0..10 {
        let dy = i as f32;
        let half = 0.65 + 0.48 * dy;
        ui.p.fill(rect(x - half, y + 3. + dy, 2. * half, 1.2), 0.6, ink);
    }
}

/// Layered morphing-card converter glyph with opposing clockwise orbital arcs.
pub fn convert_icon(ui: &Ui, r: smooth_core::Rect, busy: bool, ink: smooth_core::color::Color) {
    let k = (r.w.min(r.h) / 28.0).clamp(0.72, 1.35);
    let (cx, cy) = (r.cx(), r.cy());
    let sw = 1.55 * k;

    // Top-left source card (outline)
    let src = rect(cx - 9.2 * k, cy - 8.6 * k, 8.8 * k, 8.8 * k);
    ui.p.stroke(src, 2.5 * k, sw, ink.alpha(0.92));

    // Bottom-right converted card (soft tinted fill + crisp outline)
    let dst = rect(cx + 0.4 * k, cy - 0.2 * k, 8.8 * k, 8.8 * k);
    ui.p.fill(dst, 2.5 * k, ink.alpha(0.24));
    ui.p.stroke(dst, 2.5 * k, sw, ink);
    ui.p.circle(dst.cx(), dst.cy(), 1.35 * k, ink);

    // Top-right transfer arc (from 12→3 o'clock direction, 0.05..0.24)
    let rad = 5.6 * k;
    let acx = cx + 1.1 * k;
    let acy = cy - 0.8 * k;
    ui.p.arc(acx, acy, rad, sw, 0.04, 0.23, ink.alpha(0.9));
    // Chevron at end of top-right arc (~0.23 turns = near 3 o'clock)
    let ex1 = acx + rad * (0.23_f32 * std::f32::consts::TAU).sin();
    let ey1 = acy - rad * (0.23_f32 * std::f32::consts::TAU).cos();
    ui.p.polyline(
        &[
            (ex1 - 2.4 * k, ey1 - 2.2 * k),
            (ex1, ey1),
            (ex1 + 2.2 * k, ey1 - 2.4 * k),
        ],
        sw,
        ink.alpha(0.92),
    );

    // Bottom-left return arc (0.54..0.73)
    let bcx = cx - 1.1 * k;
    let bcy = cy + 0.8 * k;
    ui.p.arc(bcx, bcy, rad, sw, 0.54, 0.73, ink.alpha(0.9));
    let ex2 = bcx + rad * (0.73_f32 * std::f32::consts::TAU).sin();
    let ey2 = bcy - rad * (0.73_f32 * std::f32::consts::TAU).cos();
    ui.p.polyline(
        &[
            (ex2 + 2.4 * k, ey2 + 2.2 * k),
            (ex2, ey2),
            (ex2 - 2.2 * k, ey2 + 2.4 * k),
        ],
        sw,
        ink.alpha(0.92),
    );

    if busy {
        ui.p.circle(cx + 10.0 * k, cy - 9.0 * k, 3.2 * k, ui.c.good);
    }
}

fn active_groups_summary(bar: &smooth_core::config::Bar) -> String {
    let mut parts = Vec::new();
    if bar.conversion_images {
        parts.push(tr("Images"));
    }
    if bar.conversion_pdf {
        parts.push("PDF");
    }
    if bar.conversion_media {
        parts.push(tr("Audio and video"));
    }
    if parts.is_empty() {
        tr("All groups are disabled").to_string()
    } else {
        parts.join(" · ")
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
        ui.text("LocalSend v2 · Windows · macOS · Android · iOS", h, 12., 400, c.dim);
        a.cut_top(18.);
        let row = a.cut_top(72.);
        ui.card(row);
        let mut label = row.inset(14., 12.);
        label.cut_right(58.);
        ui.text(tr("PC visibility"), label.cut_top(24.), 14., 600, c.text);
        let alias = if !ui.st.cfg.bar.transfer_alias.is_empty() {
            ui.st.cfg.bar.transfer_alias.clone()
        } else {
            std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Orbit PC".into())
        };
        let hint = if on {
            format!("{alias}  ·  {}", tr("Ask before saving"))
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
        a.cut_top(13.);
        ui.center(
            tr("Drop files on the icon to send quickly"),
            a.cut_top(24.),
            12.,
            400,
            c.dim,
        );
        ui.center(
            tr("Share with Windows, macOS, Android and iOS on the same network"),
            a.cut_top(21.),
            12.,
            400,
            c.dim,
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
                "Открой LocalSend на телефоне или другом ПК",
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
            let name = p["alias"].as_str().unwrap_or("LocalSend");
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
        ui.text(&active_groups_summary(bar), h, 12.0, 400, c.dim);
        a.cut_top(18.0);
        let card = a.cut_top(72.0);
        ui.card(card);
        let mut info = card.inset(14.0, 11.0);
        let mut line1 = Vec::new();
        if bar.conversion_images {
            line1.push("PNG · JPG · WebP · BMP · TIFF");
        }
        if bar.conversion_pdf {
            line1.push("PDF · Office");
        }
        let mut line2 = String::new();
        if bar.conversion_media {
            line2 = "MP4 · WebM · GIF · MP3 · WAV · FLAC · M4A".into();
        }
        if line1.is_empty() && line2.is_empty() {
            ui.text(tr("All groups are disabled"), info.cut_top(24.0), 13.5, 600, c.text);
            ui.text(
                "Включи нужные группы в настройках конвертера",
                info,
                12.0,
                400,
                c.dim,
            );
        } else {
            let top_txt = if !line1.is_empty() {
                line1.join("  ·  ")
            } else {
                line2.clone()
            };
            let bot_txt = if !line1.is_empty() && !line2.is_empty() {
                line2
            } else if bar.conversion_pdf {
                "Для Word, Excel и PowerPoint нужен Microsoft Office".into()
            } else {
                "Встроенный движок без сторонних установок".into()
            };
            ui.text(&top_txt, info.cut_top(24.0), 13.0, 600, c.text);
            ui.text(&bot_txt, info, 11.5, 400, c.dim);
        }
        a.cut_top(14.0);
        ui.button(
            a.cut_top(44.0),
            Some(g::FOLDER),
            tr("Choose files"),
            Kind::Primary,
            action("pick_convert"),
        );
        a.cut_top(13.0);
        ui.center(
            tr("Drop files onto the converter icon for quick format choice"),
            a.cut_top(24.0),
            12.0,
            400,
            c.dim,
        );
        ui.center(
            tr("Output is saved next to the original file"),
            a.cut_top(21.0),
            12.0,
            400,
            c.dim,
        );
        return;
    }

    file_header(ui, &mut a, &s.files, tr("Choose target format"), Page::Convert);
    a.cut_top(12.0);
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
            ui.button(foot, Some(g::FOLDER), tr("Other files"), Kind::Normal, action("pick_convert"));
        }
        return;
    }

    let fs = formats(&s.files, bar);
    let rows_needed = fs.len().min(9).div_ceil(3).max(1) as f32;
    let grid_h = rows_needed * 46.0 - 7.0;
    let grid = a.cut_top(grid_h.min(138.0));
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
                grid.y + (i / 3) as f32 * 46.0,
                w,
                39.0,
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

    let mut foot = a.cut_bottom(36.0);
    if bar.localsend {
        let w_left = (foot.w - 16.0) * 0.36;
        let w_mid = (foot.w - 16.0) * 0.35;
        ui.button(foot.cut_left(w_left), Some(g::FOLDER), tr("Other files"), Kind::Normal, action("pick_convert"));
        foot.cut_left(8.0);
        ui.button(foot.cut_left(w_mid), Some(g::CAST), tr("Send instead"), Kind::Normal, action("send_current"));
        foot.cut_left(8.0);
        ui.button(foot, Some(g::STASH), tr("To stash"), Kind::Quiet, action("keep"));
    } else {
        let half = (foot.w - 8.0) * 0.5;
        ui.button(foot.cut_left(half), Some(g::FOLDER), tr("Other files"), Kind::Normal, action("pick_convert"));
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
}
