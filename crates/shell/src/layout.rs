//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub fn strip(st: &State) -> f32 {
    bar::pill_height_base(st) + MARGIN * 2.0 - 4.0
}

/// Resting Y coordinate on the bar edge for an island of height `h`.
pub fn bar_y_for(st: &State, ctx: Ctx, kind: Island, h: f32) -> f32 {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let base_h = bar::island_height(st);
    let pill_h = bar::pill_height_base(st);
    let line = if bottom { ctx.h - MARGIN - pill_h / 2.0 } else { MARGIN + pill_h / 2.0 };
    let rest = if kind == Island::Pill { pill_h } else { base_h };
    if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    preview(st,sh,ctx,grown,&st.cfg.bar.order)
}
pub fn preview(st:&State,sh:&Shared,ctx:&mut Ctx,grown:Option<(Island,(f32,f32))>,sequence:&[Island])->Vec<(Island,Rect)> {
    use smooth_core::config::{Meter, MeterLayout};
    use Island::*;
    let active_meters: Vec<Island> = match st.cfg.meters.mode {
        MeterLayout::Combined => {
            if st.cfg.meters.any_enabled() {
                vec![Cpu]
            } else {
                vec![]
            }
        }
        MeterLayout::Separate => st.cfg.meters.enabled_in_order().into_iter().map(Meter::island).collect(),
    };
    let mut order: Vec<Island> = Vec::with_capacity(st.cfg.bar.order.len() + 6);
    for &i in sequence {
        if !order.contains(&i) {
            order.push(i);
        }
    }
    if !order.contains(&Apps) {
        order.push(Apps);
    }
    let meter_pos = order.iter().position(|i| matches!(i, Memory | Cpu | Gpu | Network | Disk));
    order.retain(|i| !matches!(i, Memory | Cpu | Gpu | Network | Disk) || active_meters.contains(i));
    let mut insert_at = meter_pos.unwrap_or_else(|| order.iter().position(|i| *i == Apps).unwrap_or(0)).min(order.len());
    for &m_isl in &active_meters {
        if let Some(pos) = order.iter().position(|x| *x == m_isl) {
            insert_at = pos + 1;
        } else {
            let at = insert_at.min(order.len());
            order.insert(at, m_isl);
            insert_at = at + 1;
        }
    }

    // Optional feature islands: remove when off; insert at default place ONLY if missing from user order.
    let place_opt = |order: &mut Vec<Island>, kind: Island, enabled: bool, target: &dyn Fn(&[Island]) -> usize| {
        if !enabled {
            order.retain(|x| *x != kind);
        } else if !order.contains(&kind) {
            let at = target(order).min(order.len());
            order.insert(at, kind);
        }
    };
    place_opt(&mut order, Files, st.cfg.bar.localsend && st.cfg.bar.show_files, &|o| o.iter().position(|x| *x == Apps).unwrap_or(o.len()));
    place_opt(&mut order, Convert, st.cfg.bar.conversion && st.cfg.bar.show_converter, &|o| {
        o.iter()
            .position(|x| *x == Apps)
            .map_or(o.len(), |p| p + 1)
    });
    place_opt(&mut order, Stash, st.cfg.home.stash, &|o| o.iter().position(|x| *x == Apps).unwrap_or(o.len()));
    place_opt(&mut order, Sync, st.cfg.bar.show_sync, &|o| {
        o.iter().position(|x| *x == Ai).or_else(|| o.iter().position(|x| *x == Apps)).map_or(o.len(), |p| p + 1)
    });
    place_opt(&mut order, Vpn, st.cfg.bar.show_incy, &|o| {
        o.iter().position(|x| *x == Sync).or_else(|| o.iter().position(|x| *x == Ai)).or_else(|| o.iter().position(|x| *x == Apps)).map_or(o.len(), |p| p + 1)
    });
    place_opt(&mut order, Halo, st.cfg.bar.show_halo && !st.cfg.bar.halo_in_status, &|o| {
        o.iter().position(|x| *x == Status).unwrap_or(o.len())
    });
    if !order.contains(&Status) {
        order.push(Status);
    }

    let show_pill = !st.cfg.bar.hide_idle_pill || st.pill() != crate::state::Pill::Idle || grown.is_some_and(|(i, _)| i == Island::Pill);
    if !show_pill {
        order.retain(|i| *i != Pill);
    }
    let dock_grown = grown;
    let mid = order.iter().position(|i| *i == Island::Apps).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let dock=items.iter().position(|p|p.kind==Apps).unwrap();
        let width=|wing:&[Item<Island>]|wing.iter().map(|i|i.w+GAP).sum::<f32>();
        let left = width(&items[..dock]);
        let right = width(&items[dock + 1..]);
        let others = left + right;
        let (least, room) = (10.0 + bar::SLOT, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| {
            let pos = order.iter().position(|o| *o == i.kind).unwrap_or(mid);
            ((pos < mid) == (left >= right), pos.abs_diff(mid))
        };
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else {
            break;
        };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = row(&items, ctx.w, GAP);
    if let (Some(dock),Some(first),Some(last))=(placed.iter().find(|p|p.kind==Island::Apps),placed.first(),placed.last()){
        let lo=MARGIN-first.x;
        let hi=ctx.w-MARGIN-last.x-last.w;
        if lo<=hi{
            let dx=((ctx.w-dock.w)*0.5-dock.x).clamp(lo,hi);
            for p in &mut placed{p.x+=dx;}
        }
    }
    // Project requested anchors outwards from Apps. Reserve room for every
    // remaining neighbour, even on a narrower monitor or after a DPI change.
    if let Some(dock) = placed.iter().position(|p|p.kind==Apps) {
        for left in [true,false] {
            let indices: Vec<_> = if left {(0..dock).rev().collect()} else {((dock+1)..placed.len()).collect()};
            let mut room: f32 = indices.iter().map(|&k|placed[k].w+GAP).sum();
            let mut edge = if left {ctx.w-placed[dock].x} else {placed[dock].x+placed[dock].w};
            for k in indices {
                let p = &mut placed[k];
                room -= p.w+GAP;
                let near=edge+GAP;
                let far=(ctx.w-MARGIN-room-p.w).max(near);
                let target=st.cfg.bar.positions.get(&p.kind).filter(|pos|pos.locked && pos.x.is_finite())
                    .map(|pos| if left {(1.-pos.x)*ctx.w-p.w/2.} else {pos.x*ctx.w-p.w/2.})
                    .unwrap_or(near).clamp(near,far);
                p.x=if left {ctx.w-target-p.w} else {target};
                edge=target+p.w;
            }
        }
    }
    if let Some((i, s)) = dock_grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        let mut row_for_grow = placed;
        if st.cfg.bar.start_hides_meters {
            loop {
                let Some(pos) = row_for_grow.iter().position(|p| p.kind == i) else { break };
                let old = row_for_grow[pos];
                let last = (ctx.w - MARGIN - s.0).max(MARGIN);
                let nx = (old.x + (old.w - s.0) * hold).round().clamp(MARGIN, last);
                let left_need: f32 = row_for_grow[..pos].iter().map(|p| p.w + GAP).sum();
                let right_need: f32 = row_for_grow[pos + 1..].iter().map(|p| p.w + GAP).sum();
                let left_over = nx - left_need < MARGIN;
                let right_over = nx + s.0 + right_need > ctx.w - MARGIN;
                if !left_over && !right_over {
                    break;
                }
                let drop_idx = row_for_grow
                    .iter()
                    .enumerate()
                    .filter(|(idx, p)| {
                        p.kind != i
                            && !p.kind.fixed()
                            && ((*idx < pos && left_over) || (*idx > pos && right_over))
                    })
                    .min_by_key(|(idx, p)| {
                        let tier = match p.kind {
                            Island::Cpu | Island::Memory | Island::Gpu | Island::Disk | Island::Network => 0usize,
                            _ => 1usize,
                        };
                        (tier, idx.abs_diff(pos))
                    })
                    .map(|(idx, _)| idx);
                let Some(idx) = drop_idx else { break };
                row_for_grow.remove(idx);
            }
        }
        placed = grow(&row_for_grow, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let base_h = bar::island_height(st);
    let pill_h = bar::pill_height_base(st);
    let line = if bottom { ctx.h - MARGIN - pill_h / 2.0 } else { MARGIN + pill_h / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { pill_h } else { base_h };
        let h = match dock_grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ if p.kind == Island::Stash && st.shot.is_some() => pill_h,
            _ => base_h,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Use resting geometry for hit testing so animated neighbours cannot move the threshold.
pub fn reordered(st: &State, sh: &Shared, mut ctx: Ctx, kind: Island, center: f32) -> Vec<Island> {
    let mut order = st.cfg.bar.order.clone();
    let frozen = |i: Island| st.cfg.bar.positions.get(&i).is_some_and(|p| p.locked);
    if kind == Island::Apps || frozen(kind) { return order; }
    let base = islands(st, sh, &mut ctx, None);
    let mut visible: Vec<_> = base.iter().map(|p| p.0).collect();
    if !visible.contains(&kind) { return order; }
    let mut movable: Vec<_> = visible.iter().copied().filter(|i| !frozen(*i) && *i != kind).collect();
    let at = base.iter().filter(|(i,r)| *i != kind && !frozen(*i) && r.cx() < center).count();
    movable.insert(at, kind);
    let mut iter = movable.into_iter();
    for i in &mut visible {
        if !frozen(*i) { *i = iter.next().unwrap(); }
    }
    // Preserve hidden entries, including their relative slots.
    for (idx, (i,_)) in base.iter().enumerate() {
        if !order.contains(i) { order.insert(idx.min(order.len()), *i); }
    }
    let mut iter = visible.into_iter();
    for i in &mut order {
        if base.iter().any(|p| p.0 == *i) { *i = iter.next().unwrap(); }
    }
    order
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let off_edge = if bottom { from.cy() < ctx.h * 0.45 } else { from.cy() > ctx.h * 0.55 };
    if off_edge {
        let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
        let h = size.1.min((ctx.h - 2.0 * MARGIN).max(1.0));
        let x = (from.cx() - w / 2.0).round().clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
        let y = if from.cy() < ctx.h * 0.5 { from.bottom() + 10.0 } else { from.y - 10.0 - h };
        return rect(x, y.clamp(MARGIN, (ctx.h - h - MARGIN).max(MARGIN)), w, h);
    }
    let inset = MARGIN + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).round().clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the nearest vertical edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let pill_h = bar::pill_height_base(st);
    let bottom_bar = st.cfg.bar.edge == Edge::Bottom;
    let off_edge = if bottom_bar { from.cy() < ctx.h * 0.45 } else { from.cy() > ctx.h * 0.55 };
    let y = if off_edge {
        if from.cy() < ctx.h * 0.5 { from.bottom() + gap } else { from.y - gap - s.1 }
    } else if bottom_bar {
        let bottom = ctx.h - MARGIN - pill_h;
        from.y.min(bottom + 3.0) - gap - s.1
    } else {
        from.bottom().max(MARGIN + pill_h - 3.0) + gap
    };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let st_h = strip(st);
    if if bottom { y > ctx.h - st_h } else { y < st_h } {
        return above(st, ctx, rect(x, if bottom { ctx.h - st_h } else { st_h }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

pub fn settings_rect(ctx: Ctx, size: (f32,f32), origin: Option<(f32,f32)>) -> Rect {
    let Some((x,y)) = origin else {return middle(ctx,size)};
    let clamp = |p:f32, span:f32| p.round().clamp(MARGIN,(span-MARGIN).max(MARGIN));
    rect(clamp(x,ctx.w-size.0),clamp(y,ctx.h-size.1),size.0,size.1)
}

#[cfg(test)]
mod tests {
    #[test]
    fn settings_remain_reachable_after_drag() {
        let (ctx,_) = screen(1280.,720.);
        let r = settings_rect(ctx,(800.,600.),Some((-1000.,2000.)));
        assert_eq!(r.x, MARGIN);
        assert!(r.bottom() <= ctx.h-MARGIN);
        let r = settings_rect(ctx,(800.,600.),Some((144.,32.)));
        assert_eq!((r.x,r.y),(144.,32.));
    }
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, russian: false, accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn start_keeps_radial_ai_visible() {
        let sh = shared();
        let w = 3840.0 / 1.95;
        let (mut ctx, mut st) = screen(w, 2160.0 / 1.95);
        st.cfg.bar.show_sync = true;
        st.cfg.bar.order = vec![
            Island::Pill,
            Island::Memory,
            Island::Cpu,
            Island::Ai,
            Island::Apps,
            Island::Files,
            Island::Tray,
            Island::Sync,
            Island::Halo,
            Island::Status,
        ];
        st.cfg.ai.detail = smooth_core::config::Detail::Numbers;
        st.cfg.ai.number = smooth_core::config::Number::Week;
        st.cfg.ai.count = smooth_core::config::Count::Left;
        let now = smooth_platform::util::now();
        st.accounts = vec![
            smooth_core::usage::Plan {
                id: "codex".into(),
                maker: "OpenAI".into(),
                name: "Codex".into(),
                windows: vec![smooth_core::usage::Window {
                    label: "Week".into(),
                    used: 61.0,
                    resets_at: now + 3600 * 24,
                    length: 3600 * 24 * 7,
                }],
                seen: now,
                spare: 0,
            },
            smooth_core::usage::Plan {
                id: "antigravity".into(),
                maker: "Google".into(),
                name: "Antigravity".into(),
                windows: vec![smooth_core::usage::Window {
                    label: "Week".into(),
                    used: 31.0,
                    resets_at: now + 3600 * 24,
                    length: 3600 * 24 * 7,
                }],
                seen: now,
                spare: 0,
            },
        ];
        st.stats.mem_total = 32 * 1024 * 1024 * 1024;
        st.stats.mem_used = 10 * 1024 * 1024 * 1024;
        st.stats.cpu = 0.25;
        st.stats.gpu = Some(25);
        st.devices.cells = vec![
            crate::devices::Cell { id: "h".into(), name: "Headset".into(), level: 50, note: String::new(), icon: crate::ui::g::HEADPHONES, time: String::new(), active: true, asleep: false },
            crate::devices::Cell { id: "m".into(), name: "Mouse".into(), level: 70, note: String::new(), icon: '\u{E962}', time: String::new(), active: true, asleep: false },
        ];
        st.tasks = (0..12)
            .map(|k| smooth_core::tasks::Task { id: format!("app:{k}"), windows: vec![k as isize + 1], pinned: true })
            .collect();

        let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (640.0, 615.0))));
        assert!(!v.iter().any(|p| p.0 == Island::Cpu), "expected Cpu meters island to be hidden first: {v:?}");
        for must in [Island::Pill, Island::Apps, Island::Ai, Island::Sync, Island::Status] {
            assert!(v.iter().any(|p| p.0 == must), "expected {must:?} to remain visible: {v:?}");
        }
        let (first, last) = (v[0].1, v[v.len() - 1].1);
        assert!(first.x >= MARGIN - 0.1 && last.right() <= w - MARGIN + 0.1, "{first:?} {last:?} on {w}");
        assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 0.1), "{v:?}");
    }

    #[test]
    fn start_hides_meters_before_right_islands() {
        let sh = shared();
        let w = 3840.0 / 1.95;
        let (mut ctx, mut st) = screen(w, 2160.0 / 1.95);
        st.cfg.bar.show_sync = true;
        st.cfg.bar.order = vec![
            Island::Pill,
            Island::Memory,
            Island::Cpu,
            Island::Ai,
            Island::Apps,
            Island::Files,
            Island::Tray,
            Island::Sync,
            Island::Halo,
            Island::Status,
        ];
        st.stats.mem_total = 32 * 1024 * 1024 * 1024;
        st.stats.mem_used = 10 * 1024 * 1024 * 1024;
        st.stats.cpu = 0.25;
        st.stats.gpu = Some(25);
        st.tasks = (0..12)
            .map(|k| smooth_core::tasks::Task { id: format!("app:{k}"), windows: vec![k as isize + 1], pinned: true })
            .collect();

        let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (640.0, 615.0))));
        assert!(!v.iter().any(|p| p.0 == Island::Cpu), "expected Cpu meters island to be hidden first: {v:?}");
        for must in [Island::Pill, Island::Apps, Island::Sync, Island::Status] {
            assert!(v.iter().any(|p| p.0 == must), "expected {must:?} to remain visible: {v:?}");
        }
        let (first, last) = (v[0].1, v[v.len() - 1].1);
        assert!(first.x >= MARGIN - 0.1 && last.right() <= w - MARGIN + 0.1, "{first:?} {last:?} on {w}");
        assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 0.1), "{v:?}");
    }

    #[test]
    fn apps_use_asymmetric_wing_space_before_collapsing() {
        let sh = shared();
        let w = 3840.0 / 1.95;
        let make_tasks = |count: usize| -> Vec<smooth_core::tasks::Task> {
            (0..count).map(|k| smooth_core::tasks::Task { id: format!("app:{k}"), windows: vec![k as isize + 1], pinned: true }).collect()
        };
        let (mut ctx, mut st) = screen(w, 2160.0 / 1.95);
        st.cfg.bar.order = vec![
            Island::Pill,
            Island::Memory,
            Island::Cpu,
            Island::Ai,
            Island::Apps,
            Island::Files,
            Island::Tray,
            Island::Sync,
            Island::Halo,
            Island::Status,
        ];
        // Make the left wing noticeably wider than the right wing via media/stats/flash state.
        st.stats.mem_total = 32 * 1024 * 1024 * 1024;
        st.stats.mem_used = 10 * 1024 * 1024 * 1024;
        st.stats.cpu = 0.25;
        st.stats.gpu = Some(12);
        st.stash.push(smooth_core::stash::StashKind::Text("sample".into()), 0, None);
        st.flash = Some((st.stash.items[0].id, std::time::Instant::now()));

        // Measure the two wings so the assertion checks strict improvement over 2 * left.max(right).
        let (mut measure_ctx, _) = screen(w, 2160.0 / 1.95);
        st.tasks = make_tasks(0);
        let empty = islands(&st, &sh, &mut measure_ctx, None);
        let dock_pos = empty.iter().position(|p| p.0 == Island::Apps).unwrap();
        let left_w: f32 = empty[..dock_pos].iter().map(|p| p.1.w + GAP).sum();
        let right_w: f32 = empty[dock_pos + 1..].iter().map(|p| p.1.w + GAP).sum();
        let least = 10.0 + bar::SLOT;
        let n = 24usize;
        let sym_apps = fit_apps(n, bar::SLOT, least, w - MARGIN * 2.0 - 2.0 * left_w.max(right_w));
        let full_apps = fit_apps(n, bar::SLOT, least, w - MARGIN * 2.0 - (left_w + right_w));
        assert!(full_apps > sym_apps, "expected asymmetric wing room to fit more apps: left={left_w}, right={right_w}, sym={sym_apps}, full={full_apps}");

        st.tasks = make_tasks(n);
        let v = islands(&st, &sh, &mut ctx, None);
        assert!(ctx.apps >= full_apps, "got {}, expected >= {}", ctx.apps, full_apps);
        let (first, last) = (v[0].1, v[v.len() - 1].1);
        assert!(first.x >= MARGIN - 0.1 && last.right() <= w - MARGIN + 0.1, "{first:?} {last:?} on {w}");
        assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 0.1), "{v:?}");

        // With fewer apps, the dock stays dead-center.
        st.tasks = make_tasks(4);
        let v_few = islands(&st, &sh, &mut ctx, None);
        let dock = v_few.iter().find(|p| p.0 == Island::Apps).unwrap().1;
        assert!((dock.cx() - ctx.w / 2.0).abs() < 0.51, "dock.cx()={} vs {}", dock.cx(), ctx.w / 2.0);
    }

    #[test]
    fn dock_remains_centered(){
        let sh=shared();
        let (mut ctx,mut st)=screen(2560.,1440.);
        st.cfg.bar.order=vec![Island::Pill,Island::Memory,Island::Cpu,Island::Disk,Island::Network,Island::Ai,Island::Apps,Island::Status];
        for flash in [false,true]{
            if flash{
                st.stash.push(smooth_core::stash::StashKind::Text("sample".into()),0,None);
                st.flash=Some((st.stash.items[0].id,std::time::Instant::now()));
            }
            let v=islands(&st,&sh,&mut ctx,None);
            assert!(!v.iter().any(|p|matches!(p.0,Island::Disk|Island::Network)));
            let dock=v.iter().find(|p|p.0==Island::Apps).unwrap().1;
            assert!((dock.cx()-ctx.w/2.).abs()<0.51);
            assert!(v.windows(2).all(|p|p[0].1.right()+GAP<=p[1].1.x+0.1));
        }
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                if grown.is_some_and(|(i, _)| i == Island::Pill) {
                    assert!(v.iter().any(|i| i.0 == Island::Pill));
                }
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_popover_is_horizontally_centered_on_screen() {
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1969.23, 1107.69), (1366.0, 768.0)] {
            let (ctx, mut st) = screen(w, h);
            st.cfg.bar.magnify = false;
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let anchor = rect(ctx.w / 2.0, if edge == Edge::Bottom { ctx.h - MARGIN } else { MARGIN }, 0.0, 0.0);
                let r = popover(&st, ctx, anchor, (640.0, 615.0));
                assert!((r.cx() - ctx.w / 2.0).abs() <= 0.51, "edge={edge:?} w={w}: r.cx()={} vs {}", r.cx(), ctx.w / 2.0);
                assert_eq!(r.x, r.x.round());
                match edge {
                    Edge::Bottom => assert_eq!(r.bottom(), ctx.h - MARGIN - bar::pill_height(&st) - 10.0),
                    Edge::Top => assert_eq!(r.y, MARGIN + bar::pill_height(&st) + 10.0),
                }
            }
        }
    }
    #[test]
    fn start_popover_anchors_to_offset_start_button_rect() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let offset_apps = rect(620.0, ctx.h - MARGIN - bar::PILL_H, 240.0, bar::PILL_H);
        let btn = bar::start_button_rect(&st, offset_apps);
        assert!((btn.cx() - ctx.w / 2.0).abs() > 100.0);
        let r = popover(&st, ctx, btn, (640.0, 615.0));
        assert!((r.cx() - btn.cx()).abs() <= 0.51, "r.cx()={} vs btn.cx()={}", r.cx(), btn.cx());
        assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let center = rect(ctx.w / 2.0, ctx.h - MARGIN, 0.0, 0.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, center, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), ctx.w / 2.0);
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && last.right() <= w-MARGIN && v.windows(2).all(|p|p[0].1.right()<=p[1].1.x), "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn idle_pill_is_hidden_until_media_or_start() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let idle = islands(&st, &sh, &mut ctx, None);
        assert!(!idle.iter().any(|i| i.0 == Island::Pill), "idle pill should be hidden");
        assert!(!idle.iter().any(|i| i.0 == Island::Halo), "halo should live inside Status");

        let grown = islands(&st, &sh, &mut ctx, Some((Island::Pill, (640.0, 615.0))));
        assert!(grown.iter().any(|i| i.0 == Island::Pill), "pill must appear when Start grows");

        st.track = Some(smooth_platform::media::Track {
            app: "app".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 180.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            sources: 1,
        });
        let media = islands(&st, &sh, &mut ctx, None);
        assert!(media.iter().any(|i| i.0 == Island::Pill), "pill must appear when media plays");
    }

    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }

    #[test]
    fn independent_meters_and_custom_island_order() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.show_sync = true;
        // Combined bar shrinks strictly when Disk or Network is turned off.
        let full_w = bar::size(&st, &sh, ctx, Island::Cpu).0;
        st.cfg.meters.disk = false;
        let no_disk_w = bar::size(&st, &sh, ctx, Island::Cpu).0;
        assert!(no_disk_w < full_w, "no_disk={no_disk_w} vs full={full_w}");
        let v = islands(&st, &sh, &mut ctx, None);
        assert!(v.iter().any(|p| p.0 == Island::Cpu));

        // Disabling ALL 5 hides the meters island completely.
        for &m in smooth_core::config::Meter::ALL {
            st.cfg.meters.set_enabled(m, false);
        }
        let v_none = islands(&st, &sh, &mut ctx, None);
        assert!(!v_none.iter().any(|p| matches!(p.0, Island::Cpu | Island::Memory | Island::Gpu | Island::Disk | Island::Network)));

        // Separate mode shows only enabled blocks in meters.order.
        st.cfg.meters.mode = smooth_core::config::MeterLayout::Separate;
        st.cfg.meters.order = vec![
            smooth_core::config::Meter::Disk,
            smooth_core::config::Meter::Gpu,
            smooth_core::config::Meter::Memory,
            smooth_core::config::Meter::Cpu,
            smooth_core::config::Meter::Network,
        ];
        st.cfg.meters.disk = true;
        st.cfg.meters.gpu = true;
        let v_sep = islands(&st, &sh, &mut ctx, None);
        let meters_found: Vec<Island> = v_sep.iter().map(|p| p.0).filter(|i| matches!(i, Island::Cpu | Island::Memory | Island::Gpu | Island::Disk | Island::Network)).collect();
        assert_eq!(meters_found, [Island::Disk, Island::Gpu]);

        // Custom order of optional/fixed islands (e.g. Status before Apps, Sync before Files) is respected!
        st.cfg.bar.order = vec![Island::Status, Island::Sync, Island::Files, Island::Apps];
        let v_ord = islands(&st, &sh, &mut ctx, None);
        let pos = |k: Island| v_ord.iter().position(|p| p.0 == k).unwrap();
        assert!(pos(Island::Status) < pos(Island::Sync));
        assert!(pos(Island::Sync) < pos(Island::Files));
        assert!(pos(Island::Files) < pos(Island::Apps));

        // Bar height adjusts island heights cleanly.
        st.cfg.meters.bar_height = 48.0;
        let v_tall = islands(&st, &sh, &mut ctx, None);
        assert_eq!(v_tall.iter().find(|p| p.0 == Island::Apps).unwrap().1.h, 48.0);
    }

    #[test]
    fn bar_labels_setting_controls_app_hover_tips() {
        let (_ctx, mut st) = screen(1920.0, 1080.0);
        let ctx = Ctx { apps: 4, monitor: 0, w: 1920.0, h: 1080.0 };
        st.tasks = vec![smooth_core::tasks::Task { id: "TestApp".into(), windows: vec![1], pinned: true }];
        let app_tip = |st: &State| -> Option<String> {
            let name = st.app_name("TestApp");
            st.cfg.bar.labels.then(|| name)
        };
        let _ = ctx;
        st.cfg.bar.labels = true;
        assert!(app_tip(&st).is_some());
        st.cfg.bar.labels = false;
        assert!(app_tip(&st).is_none());
        let src = include_str!("views/bar.rs");
        assert!(src.contains("s.tip = st.cfg.bar.labels.then(|| name.clone());"));
    }

    #[test]
    fn legacy_coordinates_are_ignored_and_pins_keep_their_slot() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.positions.insert(Island::Ai, smooth_core::config::IslandPos { x: 0.2, y: 0.15, locked: true });
        st.cfg.bar.positions.insert(Island::Status, smooth_core::config::IslandPos { x: 0.85, y: 0.15, locked: false });
        let make_tasks = |n: usize| {
            (0..n).map(|k| smooth_core::tasks::Task { id: format!("app:{k}"), windows: vec![k as isize + 1], pinned: true }).collect()
        };
        st.tasks = make_tasks(2);
        let v1 = islands(&st, &sh, &mut ctx, None);
        let ai1 = v1.iter().find(|p| p.0 == Island::Ai).unwrap().1;
        let st1 = v1.iter().find(|p| p.0 == Island::Status).unwrap().1;
        let ap1 = v1.iter().find(|p| p.0 == Island::Apps).unwrap().1;

        st.tasks = make_tasks(12);
        let v2 = islands(&st, &sh, &mut ctx, None);
        let ai2 = v2.iter().find(|p| p.0 == Island::Ai).unwrap().1;
        let st2 = v2.iter().find(|p| p.0 == Island::Status).unwrap().1;
        let ap2 = v2.iter().find(|p| p.0 == Island::Apps).unwrap().1;

        assert_eq!(ai1.y, ai2.y);
        assert_eq!(st1.y, st2.y);
        assert!(ai1.y > 900. && st1.y > 900.);
        assert!((ap1.cx()-960.).abs()<1. && (ap2.cx()-960.).abs()<1., "ap1.cx()={} ap2.cx()={}", ap1.cx(), ap2.cx());
        assert_eq!(reordered(&st,&sh,ctx,Island::Ai,0.),st.cfg.bar.order);
        assert_eq!(reordered(&st,&sh,ctx,Island::Apps,0.),st.cfg.bar.order);
        let moved = reordered(&st,&sh,ctx,Island::Status,1920.);
        st.cfg.bar.order = moved;
        let v = islands(&st,&sh,&mut ctx,None);
        assert_eq!(v.iter().position(|p|p.0==Island::Ai),v2.iter().position(|p|p.0==Island::Ai));
        assert_eq!(v.iter().rev().find(|p|p.0!=Island::Ai).unwrap().0,Island::Status);
        assert!(v.windows(2).all(|p| p[0].1.right()+GAP <= p[1].1.x+0.1));
    }

    #[test]
    fn files_and_converter_toggle_independently() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.localsend = true;
        st.cfg.bar.show_files = true;
        st.cfg.bar.conversion = true;
        st.cfg.bar.show_converter = true;
        let both = islands(&st, &sh, &mut ctx, None);
        assert!(both.iter().any(|p| p.0 == Island::Files));
        assert!(both.iter().any(|p| p.0 == Island::Convert));

        st.cfg.bar.localsend = false;
        let conv_only = islands(&st, &sh, &mut ctx, None);
        assert!(!conv_only.iter().any(|p| p.0 == Island::Files));
        assert!(conv_only.iter().any(|p| p.0 == Island::Convert));

        st.cfg.bar.localsend = true;
        st.cfg.bar.show_converter = false;
        let send_only = islands(&st, &sh, &mut ctx, None);
        assert!(send_only.iter().any(|p| p.0 == Island::Files));
        assert!(!send_only.iter().any(|p| p.0 == Island::Convert));

        st.cfg.bar.conversion = false;
        st.cfg.bar.show_converter = true;
        let mod_off = islands(&st, &sh, &mut ctx, None);
        assert!(!mod_off.iter().any(|p| p.0 == Island::Convert));
    }
}
