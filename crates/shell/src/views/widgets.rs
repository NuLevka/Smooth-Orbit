//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Count, Island, Meter, MeterLayout, MeterStyle, Meters, Seat, TempShow};
use smooth_core::date::{span, Date, DAY};
use smooth_core::i18n::{capital, month, plural, tr, weekday, weekday_short};
use smooth_core::usage::{fmt_tokens, seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const TOP: usize = 6;
const TRANSPORT: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 376.0),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(4) as f32;
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory | Island::Cpu | Island::Gpu | Island::Network | Island::Disk => {
                meters_panel_size(st, ctx, *i)
            }
            Island::Ai => {
                let h = plans_height(st) + history_height(st);
                (424.0, (PAD * 2.0 + 34.0 + if h <= 0.0 { 210.0 } else { h - 10.0 }).min(max).min(720.0))
            }
            Island::Github => (400.0, 260.0),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Vpn=>(416.,470.),Island::Halo=>(350.,71.+78.*st.devices.cells.len().max(1) as f32+if st.devices.suppressed>0{34.}else{0.}),
            Island::Sync | Island::Files | Island::Convert | Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory | Island::Cpu | Island::Gpu | Island::Network | Island::Disk => {
            draw_meters_panel(ui, i);
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            let mut h = a.cut_top(28.0);
            a.cut_top(4.0);
            ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Look))).tip = Some(tr("Settings").into());
            ui.text(tr("Wallpaper"), h, 15.0, 600, c.text);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Vpn=>crate::devices::vpn(ui), Island::Halo=>crate::devices::halo(ui),
        Island::Sync | Island::Files | Island::Convert | Island::Apps => {
            let tasks = st.tasks_on(ui.ctx.monitor);
            let rest = &tasks[ui.ctx.apps.min(tasks.len())..];
            for (n, t) in rest.iter().enumerate() {
                let r = rect(12.0 + (n % 5) as f32 * 84.0, 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, 14.0, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                ui.picture(&IconRef::App(t.id.clone()), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

fn meter_title(m: Meter) -> &'static str {
    match m {
        Meter::Memory => tr("Memory"),
        Meter::Cpu => tr("Processor"),
        Meter::Gpu => tr("Graphics processor"),
        Meter::Network => tr("Network"),
        Meter::Disk => tr("Disks"),
    }
}

fn panel_meters(st: &State, focus: Island) -> Vec<Meter> {
    if st.cfg.meters.mode == MeterLayout::Combined && focus == Island::Cpu {
        st.cfg.meters.enabled_in_order()
    } else {
        Meter::from_island(focus).into_iter().collect()
    }
}

fn effective_cols(inner_w: f32, count: usize, cfg_cols: u8, style: MeterStyle, scale: f32) -> usize {
    if count <= 1 {
        return 1;
    }
    let min_col = match style {
        MeterStyle::Compact => 195.0,
        MeterStyle::Balanced => 235.0,
        MeterStyle::Detailed => 260.0,
    } * scale.clamp(0.85, 1.25);
    let gap = (12.0 * scale).clamp(8.0, 20.0);
    let max_fit = ((inner_w + gap) / (min_col + gap)).floor().max(1.0) as usize;
    let wanted = if cfg_cols == 0 { count.min(3) } else { (cfg_cols as usize).min(3) };
    wanted.min(max_fit).min(count).max(1)
}

fn block_compact(mc: &Meters, col_w: f32) -> bool {
    mc.style == MeterStyle::Compact || col_w < 235.0 || (mc.panel_height > 0.0 && mc.panel_height < 250.0)
}

fn block_height(st: &State, m: Meter, col_w: f32, compact: bool, detailed: bool, scale: f32, tscale: f32) -> f32 {
    let head = (24.0 * tscale).max(20.0) + 6.0;
    let card_pad = st.cfg.meters.padding.clamp(Meters::PAD_MIN, Meters::PAD_MAX);
    if compact {
        let base = match m {
            Meter::Memory | Meter::Cpu | Meter::Gpu => 64.0 * scale + card_pad * 1.4,
            Meter::Network => (if col_w < 215.0 { 106.0 } else { 86.0 }) * scale + card_pad * 0.8,
            Meter::Disk => {
                let n = st.stats.disks.len().clamp(1, 2) as f32;
                n * (44.0 * scale) + (n - 1.0) * 6.0 + card_pad * 0.8
            }
        };
        return (head + base).ceil();
    }
    let rows = if detailed { TOP } else { 4 };
    let row_h = (32.0 * tscale).max(26.0);
    let body = match m {
        Meter::Memory | Meter::Cpu | Meter::Gpu => {
            let chart_h = (74.0 * scale).max(60.0) + card_pad * 0.6;
            chart_h + 10.0 + (22.0 * tscale).max(18.0) + 4.0 + rows as f32 * row_h
        }
        Meter::Network => {
            let chart_h = (108.0 * scale).max(78.0);
            let cards_h = if col_w < 215.0 { 112.0 } else { 54.0 } * tscale.max(0.95);
            chart_h + 10.0 + cards_h
        }
        Meter::Disk => {
            let n = st.stats.disks.len().max(1) as f32;
            let row_d = if col_w < 235.0 { 72.0 } else { 62.0 } * scale.clamp(0.85, 1.25);
            n * row_d + 6.0 + (34.0 * scale).clamp(30.0, 42.0)
        }
    };
    (head + body).ceil()
}

fn meters_grid_metrics(st: &State, inner_w: f32, blocks: &[Meter]) -> (usize, f32, f32, bool, bool) {
    let mc = &st.cfg.meters;
    let scale = mc.scale;
    let tscale = mc.text_scale;
    let gap = (12.0 * scale).clamp(8.0, 20.0);
    let cols = effective_cols(inner_w, blocks.len(), mc.columns, mc.style, scale);
    let col_w = ((inner_w - gap * (cols.saturating_sub(1)) as f32) / cols.max(1) as f32).max(120.0);
    let compact = block_compact(mc, col_w);
    let detailed = mc.style == MeterStyle::Detailed && !compact;
    let mut total_h = 0.0;
    for (r_idx, row) in blocks.chunks(cols).enumerate() {
        if r_idx > 0 {
            total_h += gap + 4.0;
        }
        let rw = ((inner_w - gap * (row.len().saturating_sub(1)) as f32) / row.len().max(1) as f32).max(120.0);
        let row_compact = block_compact(mc, rw);
        let row_detailed = mc.style == MeterStyle::Detailed && !row_compact;
        let rh = row.iter().map(|&m| block_height(st, m, rw, row_compact, row_detailed, scale, tscale)).fold(0.0, f32::max);
        total_h += rh;
    }
    (cols, gap, total_h, compact, detailed)
}

fn meters_panel_size(st: &State, ctx: Ctx, focus: Island) -> (f32, f32) {
    let mc = &st.cfg.meters;
    let pad = mc.padding.clamp(Meters::PAD_MIN, Meters::PAD_MAX);
    let max_w = (ctx.w - 24.0).max(Meters::WIDTH_MIN);
    let max_h = (ctx.h - 90.0).max(Meters::HEIGHT_MIN);
    let blocks = panel_meters(st, focus);
    if blocks.is_empty() {
        let w = if mc.panel_width > 0.0 { mc.panel_width } else { 320.0 };
        let h = if mc.panel_height > 0.0 { mc.panel_height } else { 190.0 };
        return (w.clamp(Meters::WIDTH_MIN, max_w), h.clamp(Meters::HEIGHT_MIN, max_h));
    }
    let auto_w = {
        let pref_cols = if mc.columns == 0 { blocks.len().min(3) } else { (mc.columns as usize).min(3).min(blocks.len()) };
        let min_col = match mc.style {
            MeterStyle::Compact => 228.0,
            MeterStyle::Balanced => 286.0,
            MeterStyle::Detailed => 316.0,
        } * mc.scale.clamp(0.85, 1.3);
        let gap = (12.0 * mc.scale).clamp(8.0, 20.0);
        pad * 2.0 + pref_cols as f32 * min_col + pref_cols.saturating_sub(1) as f32 * gap
    };
    let w = (if mc.panel_width > 0.0 { mc.panel_width } else { auto_w }).clamp(Meters::WIDTH_MIN, max_w);
    let inner_w = (w - pad * 2.0).max(160.0);
    let (_, _, content_h, _, _) = meters_grid_metrics(st, inner_w, &blocks);
    let head_h = (32.0 * mc.text_scale).max(28.0) + 8.0;
    let auto_h = pad * 2.0 + head_h + content_h + 6.0;
    let h = (if mc.panel_height > 0.0 { mc.panel_height } else { auto_h }).clamp(Meters::HEIGHT_MIN, max_h);
    (w.round(), h.round())
}

fn draw_meters_panel(ui: &mut Ui, focus: Island) {
    let (st, c) = (ui.st, ui.c);
    let mc = &st.cfg.meters;
    let pad = mc.padding.clamp(Meters::PAD_MIN, Meters::PAD_MAX);
    let tscale = mc.text_scale;
    let mut a = ui.p.area().inset(pad, pad);
    let blocks = panel_meters(st, focus);

    let head_h = (30.0 * tscale).max(28.0);
    let mut h = a.cut_top(head_h);
    let grip = h.cut_right(26.0).center(24.0, 24.0);
    let gear = h.cut_right(30.0).center(28.0, 28.0);
    let tm = h.cut_right(30.0).center(28.0, 28.0);
    if mc.panel_width > 0.0 || mc.panel_height > 0.0 {
        let aw = (ui.p.measure(tr("Auto"), 11.5, 600) + 14.0).max(40.0);
        let ar = h.cut_right(aw).center(aw, 22.0);
        ui.p.fill(ar, 7.0, c.card);
        ui.center(tr("Auto"), ar, 11.5, 600, c.dim);
        ui.spot(ar, tr("Reset size"), 7.0, Act::Set(std::rc::Rc::new(|cfg| {
            cfg.meters.panel_width = 0.0;
            cfg.meters.panel_height = 0.0;
        }))).tip = Some(tr("Reset size").into());
        h.cut_right(6.0);
    }
    ui.icon_button(tm, g::SPEED, tr("Task Manager"), Act::OpenTaskManager).tip = Some(tr("Task Manager").into());
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Meters))).tip = Some(tr("Widget settings").into());
    ui.p.icon('\u{E740}', grip, 12.5, c.faint);
    ui.spot(grip, tr("Drag to resize"), 7.0, Act::ResizeMeters).tip = Some(tr("Drag to resize").into());

    let heading = if blocks.len() == 1 { meter_title(blocks[0]) } else { tr("System widget") };
    ui.text(heading, h, (15.0 * tscale).clamp(12.5, 19.0), 600, c.text);
    a.cut_top(8.0);

    if blocks.is_empty() {
        let msg_h = (22.0 * tscale).max(20.0);
        ui.center(tr("All blocks are hidden"), a.cut_top(msg_h + 16.0), (13.0 * tscale).clamp(11.0, 16.0), 400, c.dim);
        let b = a.cut_top(34.0).center(160.0, 32.0);
        ui.button(b, Some(g::SETTINGS), tr("Configure"), Kind::Primary, Act::Open(What::Settings(Page::Meters)));
        return;
    }

    let (_, _, content_h, _, _) = meters_grid_metrics(st, a.w, &blocks);
    ui.out.body = Some((a, content_h + 4.0));
}

fn body_meters_panel(ui: &mut Ui, focus: Island) {
    let st = ui.st;
    let mc = &st.cfg.meters;
    let blocks = panel_meters(st, focus);
    if blocks.is_empty() {
        return;
    }
    let mut a = ui.p.area();
    let (cols, gap, _, _, _) = meters_grid_metrics(st, a.w, &blocks);
    let scale = mc.scale;
    let tscale = mc.text_scale;
    let rad = mc.radius.clamp(Meters::RADIUS_MIN, Meters::RADIUS_MAX);
    let inner_pad = (mc.padding * 0.85).clamp(8.0, 22.0);

    for (r_idx, row) in blocks.chunks(cols).enumerate() {
        if r_idx > 0 {
            a.cut_top(gap + 4.0);
        }
        let rw = ((a.w - gap * (row.len().saturating_sub(1)) as f32) / row.len().max(1) as f32).max(120.0);
        let row_compact = block_compact(mc, rw);
        let row_detailed = mc.style == MeterStyle::Detailed && !row_compact;
        let rh = row.iter().map(|&m| block_height(st, m, rw, row_compact, row_detailed, scale, tscale)).fold(0.0, f32::max);
        let row_rect = a.cut_top(rh);
        for (&m, cell) in row.iter().zip(row_rect.columns(row.len(), gap)) {
            draw_meter_block(ui, cell, m, row_compact, row_detailed, scale, tscale, rad, inner_pad);
        }
    }
}

fn draw_meter_block(ui: &mut Ui, mut a: Rect, m: Meter, compact: bool, detailed: bool, scale: f32, tscale: f32, rad: f32, inner_pad: f32) {
    let (st, c) = (ui.st, ui.c);
    let f_head = (13.5 * tscale).clamp(11.0, 17.0);
    let f_big = (24.0 * tscale * scale.clamp(0.88, 1.15)).clamp(18.0, 32.0);
    let f_sub = (11.5 * tscale).clamp(9.5, 14.5);
    let f_row = (12.0 * tscale).clamp(10.0, 15.0);

    let mut hdr = a.cut_top((24.0 * tscale).max(20.0));
    let ic = hdr.cut_left(18.0);
    match m {
        Meter::Memory => ui.p.icon(g::MEMORY, ic, 14.5, c.dim),
        Meter::Cpu => ui.p.icon(g::CPU, ic, 14.5, c.dim),
        Meter::Gpu => gpu_icon(ui, ic, c.dim),
        Meter::Network => ui.p.icon(g::ETHERNET, ic, 14.5, c.dim),
        Meter::Disk => ui.p.icon(g::DISK, ic, 14.5, c.dim),
    }
    hdr.cut_left(6.0);
    let hdr_label = match m {
        Meter::Gpu => smooth_platform::gpu::name().unwrap_or(tr("Graphics processor")),
        _ => meter_title(m),
    };
    if m == Meter::Network && !st.net.name.is_empty() && a.w >= 210.0 {
        let nw = ui.p.measure(&st.net.name, f_sub, 400).min(a.w * 0.45) + 4.0;
        ui.right(&st.net.name, hdr.cut_right(nw), f_sub, 400, c.faint);
    }
    if matches!(m, Meter::Cpu | Meter::Gpu) {
        let show_temp = if m == Meter::Gpu { st.cfg.meters.gpu_temp != TempShow::Off } else { st.cfg.meters.cpu_temp != TempShow::Off };
        if show_temp {
            let temp = if m == Meter::Gpu { st.stats.gpu_temp } else { st.stats.cpu_temp };
            let (txt, fg, bg) = match temp {
                Some(t) if t >= 72 => {
                    let col = temp_color(&c, t);
                    (format!("{t}°C"), col, col.alpha(0.16))
                }
                Some(t) => (format!("{t}°C"), c.text, c.card),
                None => ("—°C".into(), c.faint, c.card),
            };
            let pw = (ui.p.measure(&txt, f_sub, 600) + 12.0).max(38.0).min(hdr.w * 0.42);
            let pill_h = (hdr.h - 2.0).clamp(18.0, 22.0);
            let pill = hdr.cut_right(pw).center(pw, pill_h);
            ui.p.fill(pill, 7.0, bg);
            ui.center(&txt, pill, f_sub, 600, fg);
            if temp.is_none() && m == Meter::Cpu {
                let s = ui.spot(pill, tr("CPU temperature"), 7.0, Act::None);
                s.glow = None;
                s.tip = Some(tr("Check CPU Temp in System widget settings").into());
            } else if let (Some(t), Meter::Cpu, Some(src)) = (temp, m, st.stats.cpu_temp_source) {
                let s = ui.spot(pill, tr("CPU temperature"), 7.0, Act::None);
                s.glow = None;
                s.tip = Some(format!("CPU {t}°C ({src})"));
            }
            hdr.cut_right(6.0);
        }
    }
    ui.text(hdr_label, hdr, f_head, 600, c.text);
    a.cut_top(6.0);

    let rows = if detailed { TOP } else { 4 };
    match m {
        Meter::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            let card_h = if compact { (62.0 * scale).max(56.0) + inner_pad * 0.8 } else { (74.0 * scale).max(60.0) + inner_pad * 0.6 };
            let card = a.cut_top(card_h);
            ui.p.fill(card, rad, c.card);
            let mut r = card.inset(inner_pad, (inner_pad * 0.78).max(8.0));
            let mut line = r.cut_top((30.0 * tscale).max(24.0));
            let pw = ui.p.measure(&percent(v), f_big, 600) + 8.0;
            ui.text(&percent(v), line.cut_left(pw.min(r.w * 0.52)), f_big, 600, c.text);
            if r.w >= 145.0 {
                ui.right(&format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)), line, f_sub, 500, c.dim);
            }
            r.cut_top(8.0);
            let mut bar_r = r.cut_top(5.0);
            ui.p.fill(bar_r, 2.5, c.track);
            bar_r.w = (bar_r.w * v.clamp(0.0, 1.0)).max(if v > 0.0 { 5.0 } else { 0.0 });
            ui.p.fill(bar_r, 2.5, load_color(&c, v));
            if !compact {
                a.cut_top(10.0);
                top_scaled(ui, a, true, rows, f_row);
            }
        }
        Meter::Cpu | Meter::Gpu => {
            let is_gpu = m == Meter::Gpu;
            let v = if is_gpu { st.stats.gpu.map_or(0.0, |l| l as f32 / 100.0) } else { st.stats.cpu };
            let history = if is_gpu { &st.gpu } else { &st.cpu };
            let card_h = if compact { (62.0 * scale).max(56.0) + inner_pad * 0.8 } else { (74.0 * scale).max(60.0) + inner_pad * 0.6 };
            let card = a.cut_top(card_h);
            ui.p.fill(card, rad, c.card);
            let mut r = card.inset(inner_pad, (inner_pad * 0.78).max(8.0));
            let txt = if is_gpu && st.stats.gpu.is_none() { "—".into() } else { percent(v) };
            let pw = (ui.p.measure(&txt, f_big, 600) + 12.0).min(r.w * 0.56);
            ui.text(&txt, r.cut_left(pw), f_big, 600, c.text);
            if r.w >= 48.0 {
                ui.p.chart(r, &samples(history, 60), 2.0, load_color(&c, v), true);
            }
            if !compact {
                a.cut_top(10.0);
                if is_gpu {
                    gpu_top_scaled(ui, a, rows, f_row);
                } else {
                    top_scaled(ui, a, false, rows, f_row);
                }
            }
        }
        Meter::Network => {
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            if compact {
                let mut rows_a = a;
                let items = [(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)];
                if rows_a.w < 215.0 {
                    for (l, v, col) in items {
                        let card = rows_a.cut_top(46.0 * scale);
                        rows_a.cut_top(6.0);
                        ui.p.fill(card, rad, c.card);
                        let q = card.inset(inner_pad, 6.0);
                        ui.p.circle(q.x + 4.0, q.cy() - 7.0, 3.5, col);
                        ui.text(l, rect(q.x + 14.0, q.y, q.w - 14.0, 15.0), f_sub, 400, c.dim);
                        ui.text(&speed(v), rect(q.x, q.y + 15.0, q.w, 19.0), (13.5 * tscale).clamp(11.0, 17.0), 600, c.text);
                    }
                } else {
                    let h_card = (80.0 * scale).max(68.0);
                    let card = rows_a.cut_top(h_card);
                    ui.p.fill(card, rad, c.card);
                    let mut q = card.inset(inner_pad, 8.0);
                    let chart_r = q.cut_top((h_card - 44.0).max(24.0));
                    for (k, col) in [(0, c.accent), (1, c.good)] {
                        let mut h_pts: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                        while h_pts.len() < 60 { h_pts.insert(0, 0.0); }
                        ui.p.chart(chart_r, &h_pts, 1.8, col, k == 0);
                    }
                    let line = q.cut_bottom(18.0);
                    for (cr, (sym, v, col)) in line.columns(2, 8.0).into_iter().zip([('↓', st.stats.down, c.accent), ('↑', st.stats.up, c.good)]) {
                        ui.text(&format!("{sym} {}", speed(v)), cr, f_sub, 600, col.mix(c.text, 0.45));
                    }
                }
            } else {
                let chart_h = (108.0 * scale).max(78.0);
                let r = a.cut_top(chart_h);
                a.cut_top(10.0);
                ui.p.fill(r, rad, c.card);
                for (k, col) in [(0, c.accent), (1, c.good)] {
                    let mut h_pts: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                    while h_pts.len() < 60 {
                        h_pts.insert(0, 0.0);
                    }
                    ui.p.chart(r.inset(inner_pad, 15.0), &h_pts, 2.0, col, k == 0);
                }
                ui.right(&speed(peak as f64), rect(r.x, r.y + 4.0, r.w - 10.0, 14.0), (10.5 * tscale).clamp(9.5, 13.0), 400, c.faint);
                let items = [(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)];
                let slots: Vec<Rect> = if a.w < 215.0 {
                    vec![a.cut_top(50.0), { a.cut_top(6.0); a.cut_top(50.0) }]
                } else {
                    a.cut_top((54.0 * tscale).max(48.0)).columns(2, 8.0)
                };
                for (sr, (l, v, col)) in slots.into_iter().zip(items) {
                    ui.p.fill(sr, (rad - 2.0).max(8.0), c.card);
                    let q = sr.inset((inner_pad * 0.85).max(8.0), 7.0);
                    ui.p.circle(q.x + 4.0, q.y + 8.0, 3.5, col);
                    ui.text(l, rect(q.x + 13.0, q.y, q.w - 13.0, 16.0), f_sub, 400, c.dim);
                    ui.text(&speed(v), rect(q.x, q.y + 17.0, q.w, 20.0), (14.0 * tscale).clamp(11.5, 18.0), 600, c.text);
                }
            }
        }
        Meter::Disk => {
            let max_disks = if compact { 2 } else { usize::MAX };
            if st.stats.disks.is_empty() {
                let card = a.cut_top(48.0);
                ui.p.fill(card, rad, c.card);
                ui.center("—", card, f_head, 500, c.dim);
                return;
            }
            let stack_meta = a.w < 235.0;
            let row_h = if compact { 44.0 * scale } else if stack_meta { 72.0 * scale.clamp(0.85, 1.25) } else { 62.0 * scale.clamp(0.85, 1.25) };
            for d in st.stats.disks.iter().take(max_disks) {
                let r = a.cut_top(row_h).inset(0.0, 3.0);
                ui.p.fill(r, (rad - 2.0).max(8.0), c.card);
                let mut q = r.inset(inner_pad, (inner_pad * 0.65).max(6.0));
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let meta = format!("{} {} · {} {}", percent(d.busy), tr("active"), bytes(d.free), tr("free"));
                if compact {
                    let mut t = q.cut_top(16.0);
                    let mw = ui.p.measure(&bytes(d.free), f_sub, 500) + 4.0;
                    ui.right(&bytes(d.free), t.cut_right(mw.min(q.w * 0.48)), f_sub, 500, c.dim);
                    ui.text(&name, t, f_sub, 600, c.text);
                } else if stack_meta {
                    ui.text(&name, q.cut_top(17.0), f_row, 600, c.text);
                    ui.text(&meta, q.cut_top(15.0), (10.5 * tscale).clamp(9.5, 13.5), 400, c.dim);
                } else {
                    let mut t = q.cut_top(18.0);
                    let mw = ui.p.measure(&meta, f_sub, 400) + 6.0;
                    ui.right(&meta, t.cut_right(mw.min(q.w * 0.62)), f_sub, 400, c.dim);
                    ui.text(&name, t, f_row, 600, c.text);
                }
                let b = rect(q.x, q.bottom() - 7.0, q.w, 6.0);
                let v = if st.cfg.meters.disk_mode == smooth_core::config::DiskShows::Free {
                    1.0 - d.free as f32 / d.total.max(1) as f32
                } else {
                    d.busy
                };
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v.clamp(0.0, 1.0)).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, load_color(&c, v));
                ui.spot(r, &name, (rad - 2.0).max(8.0), Act::Url(format!("{}:\\", d.letter)));
            }
            if !compact {
                a.cut_top(6.0);
                ui.button(a.cut_top((34.0 * scale).clamp(30.0, 42.0)), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
            }
        }
    }
}

fn gpu_top_scaled(ui: &mut Ui, mut a: Rect, limit: usize, font_sz: f32) {
    let (st, c) = (ui.st, ui.c);
    let row_h = (font_sz * 2.6).max(26.0);
    ui.text(tr("Top GPU processes"), a.cut_top((22.0 * (font_sz / 12.0)).max(18.0)), (font_sz - 0.5).max(9.5), 600, c.dim);
    a.cut_top(4.0);
    let status = match &st.stats.gpu_top {
        Some(v) if !v.is_empty() => {
            for (exe, value) in v.iter().take(limit) {
                let mut r = a.cut_top(row_h);
                let icon = r.cut_left(22.0).center(20.0, 20.0);
                if !std::path::Path::new(exe).is_absolute() { gpu_icon(ui, icon, c.dim); } else { ui.picture(&IconRef::App(exe.clone()), icon); }
                r.cut_left(8.0);
                let vw = ui.p.measure(&share(*value), font_sz, 600) + 6.0;
                ui.right(&share(*value), r.cut_right(vw), font_sz, 600, c.text);
                let label = match exe.rsplit('\\').next().unwrap_or(exe).to_ascii_lowercase().as_str() {
                    "dwm.exe" => "Диспетчер окон Windows".into(),
                    "csrss.exe" => "Среда выполнения Windows".into(),
                    "system" => "Система Windows".into(),
                    _ if exe.starts_with("PID ") => format!("Процесс · {exe}"),
                    _ => st.app_name(exe),
                };
                ui.text(&label, r, font_sz, 400, c.text);
            }
            return;
        }
        Some(_) => tr("No active GPU apps"),
        None if st.stats.gpu_error.is_some() => tr("GPU counters unavailable"),
        None => tr("Measuring GPU usage…"),
    };
    ui.text(status, a.cut_top(row_h), font_sz, 400, c.dim);
}

fn top_scaled(ui: &mut Ui, mut a: Rect, memory: bool, limit: usize, font_sz: f32) {
    let (st, c) = (ui.st, ui.c);
    let row_h = (font_sz * 2.6).max(26.0);
    ui.text(if memory { tr("Takes the most memory") } else { tr("Top CPU processes") }, a.cut_top((22.0 * (font_sz / 12.0)).max(18.0)), (font_sz - 0.5).max(9.5), 600, c.dim);
    a.cut_top(4.0);
    let mut list: Vec<_> = st.top.iter().collect();
    if memory {
        list.sort_by_key(|p| std::cmp::Reverse(p.memory));
    }
    for p in list.into_iter().take(limit) {
        let mut r = a.cut_top(row_h);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(22.0).center(20.0, 20.0));
        r.cut_left(8.0);
        let val = if memory { bytes(p.memory) } else { share(p.cpu) };
        let vw = ui.p.measure(&val, font_sz, 600) + 6.0;
        ui.right(&val, r.cut_right(vw), font_sz, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, font_sz, 400, c.text);
    }
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}%") } else { format!("{p:.0}%") };
    if smooth_core::i18n::russian() {
        s.replace('.', ",")
    } else {
        s
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    let gear = h.cut_right(30.0);
    ui.icon_button(rect(gear.x, gear.y + 8.0, 28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Feeds))).tip = Some(tr("Settings").into());
    h.cut_right(4.0);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} km/h", w.wind)), (tr("Humidity"), format!("{:.0}%", w.humidity))]) {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { format!("{rain:.0}%") } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(108.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&degrees(st, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words (localized `5h`/`7d` -> `5ч`/`7д` in Russian).
pub fn window_name(w: &Window) -> String {
    let raw = match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    };
    if smooth_core::i18n::russian() {
        let mut chars = raw.chars();
        if let Some(last) = chars.next_back() {
            let prefix = chars.as_str();
            if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) {
                return match last {
                    'h' | 'H' => format!("{prefix}ч"),
                    'd' | 'D' => format!("{prefix}д"),
                    'm' | 'M' => format!("{prefix}м"),
                    _ => raw.to_string(),
                };
            }
        }
    }
    raw.to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 42.0;
const LINE: f32 = 22.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{} · {} {}", window_name(w), tr("runs out in"), span(s)))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE + 10.0
}
fn plans_height(st: &State) -> f32 {
    plans(st).map(|p| plan_height(p, utc(st))).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let gear = rect(a.right() - 28.0, a.y - 2.0, 28.0, 28.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let tw = ui.p.measure(tr("AI limits"), 15.0, 600).ceil();
    let pw = ui.p.measure(what, 11.0, 500).ceil() + 14.0;
    let pill = rect(a.x + tw + 9.0, a.y + 2.0, pw, 20.0);
    ui.p.fill(pill, 7.0, c.track);
    ui.center(what, pill, 11.0, 500, c.dim);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    let total_h = plans_height(st) + history_height(st);
    if total_h <= 0.0 {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, total_h));
}

fn active_ai_filter<'a>(st: &'a State, services: &[String]) -> &'a str {
    if !st.ai_filter.is_empty() && services.iter().any(|s| s == &st.ai_filter) {
        &st.ai_filter
    } else {
        ""
    }
}

const CHART_H: f32 = 96.0;
const CHAT_ROW_H: f32 = 42.0;

fn history_height(st: &State) -> f32 {
    if !st.cfg.ai.history || st.ai_history.rows.is_empty() {
        return 0.0;
    }
    let today = st.today();
    let services = st.ai_history.services(today);
    if services.is_empty() {
        return 0.0;
    }
    let filter = active_ai_filter(st, &services);
    let sel_day = today.add(st.ai_day.clamp(-6, 0));
    let chats = st.ai_history.day_chats(sel_day, filter);
    let chips = if services.len() >= 2 { 28.0 } else { 0.0 };
    let cap = if st.ai_more { 12 } else { 5 };
    let list_h = if chats.is_empty() {
        26.0
    } else {
        chats.len().min(cap) as f32 * CHAT_ROW_H + if chats.len() > 5 { 26.0 } else { 0.0 }
    };
    26.0 + 24.0 + chips + 4.0 + CHART_H + 14.0 + 24.0 + list_h + 14.0
}

fn history_color(name: &str, c: &smooth_core::color::Palette) -> smooth_core::color::Color {
    let base = ai_color(name, c, 0.5);
    if c.dark { base.mix(smooth_core::color::rgb(0xF5EEE9), 0.18) }
    else { base.mix(smooth_core::color::rgb(0x142331), 0.24) }
}

fn ai_history_card(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let services = st.ai_history.services(today);
    if services.is_empty() {
        return;
    }
    let filter = active_ai_filter(st, &services);
    let sel_offset = st.ai_day.clamp(-6, 0);
    let sel_day = today.add(sel_offset);
    let (week_active, _week_cached) = st.ai_history.week_totals(today, filter);
    let (day_active, day_cached) = st.ai_history.day_totals(sel_day, filter);
    let chats = st.ai_history.day_chats(sel_day, filter);

    ui.card(r);
    let mut q = r.inset(15.0, 13.0);

    // Header
    let mut head = q.cut_top(24.0);
    let week_lbl = format!("{} {}", fmt_tokens(week_active), tr("tok"));
    let lw = ui.p.measure(&week_lbl, 12.5, 600) + 6.0;
    ui.right(&week_lbl, head.cut_right(lw), 12.5, 600, c.dim);
    ui.text(tr("7-day usage"), head, 14.0, 600, c.text);

    // Filter chips (only when 2+ services exist)
    if services.len() >= 2 {
        let mut chip_row = q.cut_top(28.0);
        let mut draw_chip = |label: &str, key: &str, dot: Option<smooth_core::color::Color>| {
            let active = filter == key;
            let text_w = ui.p.measure(label, 11.5, if active { 600 } else { 400 });
            let w = (text_w + if dot.is_some() { 26.0 } else { 16.0 }).min(chip_row.w);
            if w < 18.0 {
                return;
            }
            let cr = chip_row.cut_left(w);
            chip_row.cut_left(6.0);
            let pill = rect(cr.x, cr.y + 3.0, cr.w, 22.0);
            // alpha() replaces opacity. Keep neutral surfaces quiet in both themes.
            let bg = if active {
                dot.unwrap_or(c.accent).alpha(if c.dark { 0.21 } else { 0.16 })
            } else { c.track.alpha(if c.dark { 0.075 } else { 0.055 }) };
            ui.p.fill(pill, 11.0, bg);
            let mut inner = pill.inset(8.0, 0.0);
            if let Some(dc) = dot {
                let dr = inner.cut_left(6.0);
                ui.p.circle(dr.cx(), pill.cy(), 3.0, dc);
                inner.cut_left(4.0);
            }
            ui.center(label, inner, 11.5, if active { 600 } else { 400 }, if active { c.text } else { c.dim });
            ui.spot(pill, label, 11.0, Act::AiFilter(key.to_string())).role = Role::Radio(active);
        };
        draw_chip(tr("All"), "", None);
        for svc in &services {
            draw_chip(svc, svc, Some(history_color(svc, &c)));
        }
    }

    q.cut_top(4.0);

    // 7-day stacked bar chart
    let chart = q.cut_top(CHART_H);
    let week: Vec<Date> = (-6..=0).map(|i| today.add(i)).collect();
    let max_active = week
        .iter()
        .map(|d| st.ai_history.day_totals(*d, filter).0)
        .max()
        .unwrap_or(0)
        .max(1) as f32;
    for (d, col_r) in week.into_iter().zip(chart.columns(7, 8.0)) {
        let is_sel = d == sel_day;
        let (da, dc) = st.ai_history.day_totals(d, filter);
        let segs = st.ai_history.day_service_totals(d, filter);
        let bar = rect(col_r.x + 4.0, col_r.y, (col_r.w - 8.0).max(6.0), col_r.h - 22.0);
        ui.p.fill(bar, 6.0, c.track.alpha(if is_sel { 0.12 } else if c.dark { 0.055 } else { 0.045 }));
        if da > 0 {
            let total_h = (bar.h * (da as f32 / max_active)).max(6.0).min(bar.h);
            let mut y = bar.bottom();
            let seg_count = segs.len();
            for (idx, (svc, val)) in segs.into_iter().enumerate() {
                let sh = if idx + 1 == seg_count {
                    (y - (bar.bottom() - total_h)).max(2.0)
                } else {
                    (total_h * (val as f32 / da as f32)).max(2.0)
                };
                let col = history_color(&svc, &c);
                let fill_col = if is_sel { col } else { col.alpha(0.68) };
                let top = (y - sh).max(bar.y);
                let seg_r = rect(bar.x, top, bar.w, (y - top).max(1.0));
                let radius = (if seg_count == 1 || idx == 0 || idx + 1 == seg_count { 5.0_f32 } else { 2.0 }).min(seg_r.h * 0.5);
                ui.p.fill(seg_r, radius, fill_col);
                y = top;
            }
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(col_r.x - 4.0, col_r.bottom() - 17.0, col_r.w + 8.0, 15.0),
            11.0,
            if is_sel { 600 } else { 400 },
            if is_sel { c.text } else { c.dim },
        );
        let tip = if da > 0 || dc > 0 {
            format!("{} {}: {} {} · {} {}", weekday_short(d.weekday()).trim_end_matches('.'), d.d, fmt_tokens(da), tr("tok"), tr("cache"), fmt_tokens(dc))
        } else {
            format!("{} {}", weekday_short(d.weekday()).trim_end_matches('.'), d.d)
        };
        ui.spot(col_r, &tip, 8.0, Act::AiDay(d.days() - today.days())).role = Role::Radio(is_sel);
    }

    q.cut_top(6.0);
    ui.p.fill(rect(q.x, q.y, q.w, 1.0), 0.0, c.line);
    q.cut_top(7.0);

    // Selected day summary row
    let mut sum_r = q.cut_top(24.0);
    let day_label = match sel_offset {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => format!("{} · {} {}", weekday_short(sel_day.weekday()).trim_end_matches('.'), sel_day.d, month(sel_day.m)),
    };
    if day_active > 0 || day_cached > 0 {
        let right_txt = format!("{} {} · {} {}", fmt_tokens(day_active), tr("tok"), tr("cache"), fmt_tokens(day_cached));
        let rw = ui.p.measure(&right_txt, 11.5, 400) + 6.0;
        ui.right(&right_txt, sum_r.cut_right(rw), 11.5, 400, c.dim);
    }
    ui.text(&day_label, sum_r, 12.5, 600, c.text);

    // Per-chat breakdown
    if chats.is_empty() {
        ui.text(tr("No usage recorded that day"), q.cut_top(26.0), 12.5, 400, c.dim);
        return;
    }
    let cap = if st.ai_more { 12 } else { 5 };
    let denom = day_active.max(1) as f32;
    for row in chats.iter().take(cap) {
        let mut rr = q.cut_top(CHAT_ROW_H).inset(0.0, 2.0);
        let col = history_color(&row.service, &c);
        let mut top = rr.cut_top(18.0);
        let val_s = fmt_tokens(row.active());
        let vw = ui.p.measure(&val_s, 12.5, 600) + 6.0;
        ui.right(&val_s, top.cut_right(vw), 12.5, 600, c.text);
        let dot = top.cut_left(10.0);
        ui.p.circle(dot.x + 3.0, top.cy(), 3.0, col);
        top.cut_left(3.0);
        ui.text(&row.title, top, 12.5, 500, c.text);

        let sub = rr.cut_top(15.0);
        let mut parts = vec![row.service.clone()];
        if !row.model.is_empty() {
            parts.push(row.model.clone());
        }
        if row.cached > 0 {
            parts.push(format!("{} {}", tr("cache"), fmt_tokens(row.cached)));
        }
        ui.text(&parts.join(" · "), sub, 10.5, 400, c.dim);

        let track = rect(rr.x, rr.y + 1.0, rr.w, 3.0);
        ui.p.fill(track, 1.5, c.track);
        let frac = (row.active() as f32 / denom).clamp(0.03, 1.0);
        if row.active() > 0 {
            ui.p.fill(rect(track.x, track.y, (track.w * frac).max(6.0), 3.0), 1.5, col);
        }
    }
    if chats.len() > 5 {
        let more_r = q.cut_top(26.0);
        let label = if st.ai_more { tr("Show less") } else { tr("Show more") };
        ui.p.fill(rect(more_r.x, more_r.y + 3.0, more_r.w, 22.0), 8.0, c.track);
        ui.center(label, rect(more_r.x, more_r.y + 3.0, more_r.w, 22.0), 11.5, 500, c.dim);
        ui.spot(rect(more_r.x, more_r.y + 3.0, more_r.w, 22.0), label, 8.0, Act::AiMore);
    }
}
fn format_reset_when(resets_at: i64, now_utc: i64, reset_local: i64, today_local: Date, h24: bool) -> String {
    if resets_at == 0 {
        return String::new();
    }
    let left = resets_at - now_utc;
    if left <= 0 {
        return tr("just reset").into();
    }
    let clock_str = smooth_core::date::clock_padded(smooth_core::date::minutes(reset_local), h24);
    let reset_date = Date::of(reset_local);
    let diff = reset_date.days() - today_local.days();
    if smooth_core::i18n::russian() {
        if diff <= 0 {
            format!("{} {} · в {}", tr("resets in"), span(left), clock_str)
        } else if diff == 1 {
            format!("{} {} · завтра в {}", tr("resets in"), span(left), clock_str)
        } else {
            format!("{} {} · {} {}, {}", tr("resets in"), span(left), reset_date.d, smooth_core::i18n::month_short(reset_date.m), clock_str)
        }
    } else if diff <= 0 {
        format!("{} {} · {}", tr("resets in"), span(left), clock_str)
    } else if diff == 1 {
        format!("{} {} · tomorrow {}", tr("resets in"), span(left), clock_str)
    } else {
        format!("{} {} · {} {}, {}", tr("resets in"), span(left), reset_date.d, smooth_core::i18n::month_short(reset_date.m), clock_str)
    }
}

fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    ui.p.stroke(r, 16.0, 1.0, c.line);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    let icon = h.cut_left(22.0);
    if let Some(b) = ai_icon_key(st,&p.name,&p.maker).and_then(|key| st.mono_icon(&key,c.text)) {
        ui.p.image_fit(&b, icon.center(20.,20.), 1.);
    } else if let Some(app) = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.maker)) {
        ui.picture(&IconRef::App(app.id.clone()), icon);
    } else {
        letter(ui.p, &c, &p.maker, icon);
    }
    h.cut_left(9.0);
    if now - p.seen > 1800 {
        let old = format!("{} {}", tr("Last seen"), span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 8.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        let mw = (ui.p.measure(&p.maker, 10.5, 500).ceil() + 12.0).min(h.w);
        if mw >= 24.0 {
            let pill = rect(h.x, h.cy() - 9.0, mw, 18.0);
            ui.p.fill(pill, 6.0, c.track);
            ui.center(&p.maker, pill, 10.5, 500, c.dim);
        }
    }
    // Consistent order across all providers: short session window (5h/5ч) above weekly (7d/7д).
    let mut sorted_windows = p.windows.clone();
    sorted_windows.sort_by_key(|w| (w.length == 0, w.length));
    for w in &sorted_windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v >= 0.80 { c.bad } else { c.text });
        let reset_local = smooth_platform::util::to_local(w.resets_at);
        let today_local = Date::of(smooth_platform::util::to_local(now));
        let when = format_reset_when(w.resets_at, now, reset_local, today_local, st.h24());
        let long = ui.p.measure(&when, 11.5, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 11.5, 400, c.faint);
        ui.text(&window_name(&w), t, 12.5, 500, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 6.0);
        let brand = if v >= 0.80 {
            c.bad
        } else if st.cfg.ai.brand_colors {
            ai_color(&format!("{} {}", p.name, p.maker), &c, v)
        } else {
            load_color(&c, v)
        };
        let track = if v >= 0.80 { c.bad.alpha(0.28) } else { c.track };
        ui.p.fill(bar, 3.0, track);
        if shown > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(6.0), 6.0), 3.0, brand);
        }
        // Flush pace tick.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 1.0, 2.0, 8.0), 1.0, c.text.alpha(0.60));
        }
    }
    if let Some(t) = trouble(p, now) {
        let row = q.cut_top(LINE);
        ui.p.circle(row.x + 3.0, row.cy(), 2.5, c.warn);
        ui.text(&t, rect(row.x + 10.0, row.y, row.w - 10.0, row.h), 11.5, 500, c.warn);
    }
    if p.spare > 0 {
        ui.text(
            &plural(p.spare as u64, "reset left to use", "resets left to use"),
            q.cut_top(LINE),
            12.0,
            400,
            c.dim,
        );
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    let mut h = a.cut_top(28.0);
    a.cut_top(4.0);
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Feeds))).tip = Some(tr("Settings").into());
    let uw = ui.p.measure(user, 12.5, 400) + 6.0;
    ui.right(user, h.cut_right(uw), 12.5, 400, c.dim);
    ui.text("GitHub", h, 15.0, 600, c.text);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 13.0, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + 13.0, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Privacy))).tip = Some(tr("Settings").into());
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let st = ui.st;
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let rows = list.len().div_ceil(4).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;

        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, _player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    ui.out.thumbs.push((w.hwnd, shot));
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if let What::Widget(i) = w {
        if matches!(i, Island::Memory | Island::Cpu | Island::Gpu | Island::Network | Island::Disk) {
            body_meters_panel(ui, *i);
            return;
        }
    }
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        for p in &all {
            let r = a.cut_top(plan_height(p, utc(st)));
            plan(ui, rect(r.x, r.y, r.w, r.h - 10.0), p);
        }
        let hh = history_height(st);
        if hh > 0.0 {
            let r = a.cut_top(hh);
            ai_history_card(ui, rect(r.x, r.y, r.w, r.h - 10.0));
        }
        return;
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, russian: false, accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }

    #[test]
    fn meter_blocks_are_independent_and_panel_adapts_to_extremes() {
        let mut st = example();
        st.stats.mem_total = 32 * 1024 * 1024 * 1024;
        st.stats.mem_used = 12 * 1024 * 1024 * 1024;
        st.stats.cpu = 0.42;
        st.stats.gpu = Some(37);
        let ctx = Ctx { w: 1920.0, h: 1080.0, monitor: 1, apps: 6 };

        // Disabling Disk hides ONLY Disk
        st.cfg.meters.disk = false;
        let list = panel_meters(&st, Island::Cpu);
        assert_eq!(list, [Meter::Memory, Meter::Cpu, Meter::Gpu, Meter::Network]);

        // Disabling Network hides ONLY Network
        st.cfg.meters.disk = true;
        st.cfg.meters.network = false;
        let list = panel_meters(&st, Island::Cpu);
        assert_eq!(list, [Meter::Memory, Meter::Cpu, Meter::Gpu, Meter::Disk]);

        // Disabling CPU leaves Memory, GPU, Network, Disk intact in Combined mode
        st.cfg.meters.network = true;
        st.cfg.meters.cpu = false;
        let list = panel_meters(&st, Island::Cpu);
        assert_eq!(list, [Meter::Memory, Meter::Gpu, Meter::Network, Meter::Disk]);

        // Single block edge case for every meter
        for &only in Meter::ALL {
            st.cfg.meters = Meters::default();
            for &m in Meter::ALL {
                st.cfg.meters.set_enabled(m, m == only);
            }
            assert_eq!(panel_meters(&st, Island::Cpu), [only]);
            let (w, h) = size(&st, ctx, &What::Widget(Island::Cpu));
            assert!(w >= Meters::WIDTH_MIN && h >= Meters::HEIGHT_MIN, "{only:?}: {w}x{h}");
            assert_eq!(effective_cols(w - 28.0, 1, 3, st.cfg.meters.style, st.cfg.meters.scale), 1);
        }

        // All disabled shows clean empty panel size
        st.cfg.meters = Meters::default();
        for &m in Meter::ALL {
            st.cfg.meters.set_enabled(m, false);
        }
        assert!(panel_meters(&st, Island::Cpu).is_empty());
        let (ew, eh) = size(&st, ctx, &What::Widget(Island::Cpu));
        assert!(ew >= Meters::WIDTH_MIN && eh >= Meters::HEIGHT_MIN);

        // Extreme sizes with all 5 blocks enabled
        st.cfg.meters = Meters::default();
        assert_eq!(effective_cols(212.0, 5, 0, MeterStyle::Balanced, 1.0), 1);
        assert_eq!(effective_cols(520.0, 5, 0, MeterStyle::Balanced, 1.0), 2);
        assert_eq!(effective_cols(960.0, 5, 0, MeterStyle::Balanced, 1.0), 3);
        st.cfg.meters.panel_width = Meters::WIDTH_MIN;
        st.cfg.meters.panel_height = Meters::HEIGHT_MIN;
        assert_eq!(size(&st, ctx, &What::Widget(Island::Cpu)), (Meters::WIDTH_MIN, Meters::HEIGHT_MIN));
        st.cfg.meters.panel_width = Meters::WIDTH_MAX;
        st.cfg.meters.panel_height = Meters::HEIGHT_MAX;
        assert_eq!(size(&st, ctx, &What::Widget(Island::Cpu)), (Meters::WIDTH_MAX, Meters::HEIGHT_MAX));
    }

    #[test]
    fn ai_reset_when_shows_exact_local_clock_time() {
        let day = Date::new(2026, 12, 30);
        let today_local = day;
        let now_utc = day.at(17 * 60 + 17); // e.g. 20:17 local (+3h)

        let same_day_left = 2 * 3600 + 47 * 60;
        let same_day_reset_utc = now_utc + same_day_left;
        let same_day_reset_local = day.at(23 * 60 + 4);

        let tomorrow_left = 4 * 3600 + 58 * 60;
        let tomorrow_reset_utc = now_utc + tomorrow_left;
        let tomorrow_reset_local = day.add(1).at(1 * 60 + 15);

        let multi_left = 6 * DAY + 14 * 3600;
        let multi_reset_utc = now_utc + multi_left;
        let multi_reset_local = Date::new(2027, 1, 6).at(10 * 60 + 17);

        smooth_core::i18n::set_russian(true);
        assert_eq!(format_reset_when(0, now_utc, 0, today_local, true), "");
        assert_eq!(format_reset_when(now_utc, now_utc, day.at(20 * 60 + 17), today_local, true), "только что сброшен");
        assert_eq!(
            format_reset_when(same_day_reset_utc, now_utc, same_day_reset_local, today_local, true),
            "сброс через 2ч 47м · в 23:04"
        );
        assert_eq!(
            format_reset_when(tomorrow_reset_utc, now_utc, tomorrow_reset_local, today_local, true),
            "сброс через 4ч 58м · завтра в 01:15"
        );
        assert_eq!(
            format_reset_when(multi_reset_utc, now_utc, multi_reset_local, today_local, true),
            "сброс через 6д 14ч · 6 янв, 10:17"
        );

        smooth_core::i18n::set_russian(false);
        assert_eq!(format_reset_when(now_utc - 5, now_utc, day.at(20 * 60 + 12), today_local, true), "just reset");
        assert_eq!(
            format_reset_when(same_day_reset_utc, now_utc, same_day_reset_local, today_local, true),
            "resets in 2h 47m · 23:04"
        );
        assert_eq!(
            format_reset_when(same_day_reset_utc, now_utc, same_day_reset_local, today_local, false),
            "resets in 2h 47m · 11:04 PM"
        );
        assert_eq!(
            format_reset_when(tomorrow_reset_utc, now_utc, tomorrow_reset_local, today_local, true),
            "resets in 4h 58m · tomorrow 01:15"
        );
        assert_eq!(
            format_reset_when(multi_reset_utc, now_utc, multi_reset_local, today_local, true),
            "resets in 6d 14h · 6 Jan, 10:17"
        );
    }
}


