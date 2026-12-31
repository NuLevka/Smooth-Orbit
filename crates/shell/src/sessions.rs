//! Long-lived battery session archive and the self-learning ETA curves built from it.
//!
//! Halo's own history files are intentionally short-lived: `history.json` resets on every
//! charge (active-use samples for one discharge cycle) and `day-history.json` keeps only 48
//! hours.  This store keeps compact charge/discharge sessions across restarts and derives
//! per-percent time curves from them (seconds to drop/charge each 1% band), so predictions
//! survive a fresh charge or a mouse that sleeps between short bursts of usage.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

const MAX_SESSIONS: usize = 160;
const RETENTION_SECS: f64 = 365.0 * 86400.0;
const SESSION_GAP: f64 = 24.0 * 3600.0;
const LIVE_MAX_DT: f64 = 120.0;
const SAVE_EVERY: f64 = 60.0;

// day-history.json flags (Halo DayHistory.cs)
const DAY_ONLINE: u64 = 1;
const DAY_CHARGING: u64 = 2;
const DAY_KNOWN: u64 = 4;
const DAY_COARSE: u64 = 8;
const DAY_ASLEEP: u64 = 16;

fn default_version() -> u32 {
    1
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BatterySessions {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub backfilled: bool,
    #[serde(default)]
    devices: HashMap<String, DeviceLog>,
    #[serde(skip)]
    dirty: bool,
    #[serde(skip)]
    urgent: bool,
    #[serde(skip)]
    saved_at: f64,
}

impl Default for BatterySessions {
    fn default() -> Self {
        Self {
            version: default_version(),
            backfilled: false,
            devices: HashMap::new(),
            dirty: false,
            urgent: false,
            saved_at: 0.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct DeviceLog {
    #[serde(default)]
    sessions: Vec<Session>,
    #[serde(default)]
    open: Option<Session>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    prev_known: bool,
    #[serde(default)]
    prev_charging: bool,
    #[serde(default)]
    prev_active: bool,
    #[serde(default)]
    prev_level: Option<u8>,
    #[serde(default)]
    last_t: f64,
    #[serde(default)]
    ignore_charge: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Session {
    kind: String,
    start: f64,
    end: f64,
    start_level: u8,
    end_level: u8,
    /// Active-use seconds for discharge, wall charging seconds for charge.
    secs: f64,
    /// `[cumulative_secs, level]` at each level change.
    points: Vec<[f64; 2]>,
}

impl Session {
    fn new(kind: &str, at: f64, level: u8) -> Self {
        Self {
            kind: kind.into(),
            start: at,
            end: at,
            start_level: level,
            end_level: level,
            secs: 0.0,
            points: vec![[0.0, level as f64]],
        }
    }

    fn level(&self) -> u8 {
        self.points
            .last()
            .map(|p| p[1].round().clamp(0.0, 100.0) as u8)
            .unwrap_or(self.end_level)
    }
}

#[derive(Clone, Copy, Debug)]
struct Obs {
    known: bool,
    charging: bool,
    active: bool,
    full: bool,
    level: u8,
}

fn finalize(log: &mut DeviceLog, at: f64, urgent: &mut bool) {
    let Some(mut s) = log.open.take() else { return };
    s.end = at.max(s.end);
    if s.points.len() < 2 || s.secs < 30.0 {
        return;
    }
    s.end_level = s.level();
    log.sessions.push(s);
    if log.sessions.len() > MAX_SESSIONS {
        let drop = log.sessions.len() - MAX_SESSIONS;
        log.sessions.drain(..drop);
    }
    *urgent = true;
}

fn transition(log: &mut DeviceLog, obs: Obs, at: f64, urgent: &mut bool) {
    if !obs.known {
        log.prev_known = false;
        log.prev_charging = false;
        log.prev_active = false;
        return;
    }
    let lvl = obs.level.min(100);
    if obs.charging {
        // Charging ends any discharge cycle.
        if log.open.as_ref().is_some_and(|s| s.kind != "charge") {
            finalize(log, at, urgent);
        }
        if log.open.as_ref().is_some_and(|s| s.kind == "charge") {
            let mut complete = false;
            if let Some(s) = log.open.as_mut() {
                let cur = s.level();
                if obs.full || lvl >= 100 {
                    let target = if obs.full { 100 } else { lvl };
                    if target > cur {
                        s.points.push([s.secs, target as f64]);
                    }
                    complete = true;
                } else if lvl > cur {
                    s.points.push([s.secs, lvl as f64]);
                }
                s.end = at;
                s.end_level = s.level();
            }
            if complete {
                finalize(log, at, urgent);
                log.ignore_charge = true;
            }
        } else if log.open.is_none() && !log.ignore_charge {
            if obs.full || lvl >= 100 {
                // Already full when the plug is first seen: nothing to estimate.
                log.ignore_charge = true;
            } else {
                log.open = Some(Session::new("charge", at, lvl));
            }
        }
    } else {
        // Unplugged (or charging stopped): a new charging cycle may start later.
        log.ignore_charge = false;
        if log.open.as_ref().is_some_and(|s| s.kind == "charge") {
            finalize(log, at, urgent);
        }
        let mut replace = false;
        if let Some(s) = log.open.as_mut() {
            if s.kind == "discharge" {
                let cur = s.level();
                if lvl > cur + 10 {
                    // A big rise while unplugged means a charge happened out of sight.
                    replace = true;
                } else if lvl > cur {
                    // Small upward steps (5% ADC/cache jitter) are not real drain evidence;
                    // keep the session continuous and anchored at the lower level.
                    s.end = at;
                } else if lvl < cur {
                    if cur >= 100 {
                        // A long stay at 100% (top-off / dock) is not drain evidence.
                        s.secs = 0.0;
                        s.points.clear();
                        s.points.push([0.0, lvl as f64]);
                        s.start = at;
                        s.start_level = lvl;
                    } else {
                        s.points.push([s.secs, lvl as f64]);
                    }
                    s.end = at;
                    s.end_level = lvl;
                } else {
                    s.end = at;
                }
            }
        }
        if replace {
            finalize(log, at, urgent);
            log.open = Some(Session::new("discharge", at, lvl));
        } else if log.open.is_none() && (obs.active || lvl < 100) {
            log.open = Some(Session::new("discharge", at, lvl));
        }
    }
    log.prev_known = true;
    log.prev_charging = obs.charging;
    log.prev_active = obs.active;
    log.prev_level = Some(lvl);
}

fn accumulate(log: &mut DeviceLog, dt: f64, at: f64) {
    if !(dt > 0.0) {
        return;
    }
    if let Some(s) = log.open.as_mut() {
        let counts = if s.kind == "charge" {
            log.prev_known && log.prev_charging
        } else if s.kind == "discharge" {
            log.prev_known && !log.prev_charging && log.prev_active
        } else {
            false
        };
        if counts {
            s.secs += dt;
            s.end = at.max(s.end);
        }
    }
}

fn feed_segment(log: &mut DeviceLog, obs: Obs, start: f64, end: f64, urgent: &mut bool) {
    transition(log, obs, start, urgent);
    accumulate(log, (end - start).max(0.0), end);
    log.last_t = log.last_t.max(end);
}

fn observe_live(log: &mut DeviceLog, obs: Obs, now: f64, urgent: &mut bool) {
    if log.last_t > 0.0 {
        let dt = now - log.last_t;
        if dt > SESSION_GAP {
            finalize(log, log.last_t, urgent);
            log.prev_known = false;
            log.prev_charging = false;
            log.prev_active = false;
        } else if dt > 0.0 && dt <= LIVE_MAX_DT {
            accumulate(log, dt, log.last_t + dt);
        }
    }
    transition(log, obs, now, urgent);
    log.last_t = now;
}

fn day_obs(level: f64, flags: u64) -> Obs {
    let known = (flags & DAY_KNOWN) != 0 && (flags & DAY_COARSE) == 0 && (0.0..=100.0).contains(&level);
    let asleep = (flags & DAY_ASLEEP) != 0;
    let online = (flags & DAY_ONLINE) != 0 && !asleep;
    let charging = (flags & DAY_CHARGING) != 0;
    Obs {
        known,
        charging,
        active: online,
        full: false,
        level: level.round().clamp(0.0, 100.0) as u8,
    }
}

impl BatterySessions {
    pub fn should_save(&self, now: f64) -> bool {
        self.dirty && (self.urgent || self.saved_at <= 0.0 || now - self.saved_at >= SAVE_EVERY)
    }

    pub fn mark_saved(&mut self, now: f64) {
        self.dirty = false;
        self.urgent = false;
        self.saved_at = now;
    }

    /// Turn the 48-hour day-history timeline into completed/open sessions once on first run.
    pub fn backfill_day_history(&mut self, day: &Value, _now: f64) {
        if self.backfilled {
            return;
        }
        self.ingest_day(day, false);
        self.backfilled = true;
        self.dirty = true;
        self.saved_at = 0.0;
    }

    /// Pick up day-history rows recorded while Smooth was not running (restart, update, reboot).
    pub fn sync_day_history(&mut self, day: &Value) {
        if !self.backfilled {
            return;
        }
        self.ingest_day(day, true);
        self.dirty = true;
        self.saved_at = 0.0;
    }

    fn ingest_day(&mut self, day: &Value, tail_only: bool) {
        let Some(map) = day["devices"].as_object() else {
            return;
        };
        for (key, value) in map {
            let Some(rows) = value.as_array() else { continue };
            let log = self.devices.entry(key.clone()).or_default();
            let from = if tail_only && log.last_t > 0.0 { Some(log.last_t) } else { None };
            let mut prev_end: Option<f64> = from;
            let mut urgent = false;
            for x in rows.chunks_exact(4) {
                let Some(start) = x[0].as_f64() else { continue };
                let Some(end) = x[1].as_f64() else { continue };
                let Some(level) = x[2].as_f64() else { continue };
                let flags = x[3].as_u64().unwrap_or(0);
                let mut start = start.max(0.0);
                let mut end = end.max(start);
                if let Some(from) = from {
                    if end <= from {
                        continue;
                    }
                    start = start.max(from);
                    end = end.max(start);
                }
                if let Some(p) = prev_end {
                    if start - p > SESSION_GAP {
                        finalize(log, p, &mut urgent);
                        log.prev_known = false;
                        log.prev_charging = false;
                        log.prev_active = false;
                    }
                }
                let obs = day_obs(level, flags);
                feed_segment(log, obs, start, end, &mut urgent);
                prev_end = Some(end);
            }
            if urgent {
                self.urgent = true;
            }
        }
    }

    /// Feed current status.json readings. Called from the widget's periodic poll.
    pub fn ingest_live(&mut self, status: &Value, now: f64) {
        if status["running"] != true {
            return;
        }
        let Some(devices) = status["devices"].as_array() else { return };
        let mut urgent = false;
        for d in devices {
            let Some(key) = d["key"].as_str() else { continue };
            if key.is_empty() {
                continue;
            }
            let level = d["level"].as_u64().filter(|n| *n <= 100).map(|n| n as u8);
            let approx_coarse = d["approx"].as_str().is_some_and(|s| s.starts_with("about "));
            let known = d["charging_known"] != false && level.is_some() && !approx_coarse;
            let asleep = d["asleep"] == true;
            let online = d["online"] == true && !asleep && d["polling_stale"] != true;
            let charging = d["charging"] == true && online;
            let full = d["full"] == true;
            let obs = Obs {
                known,
                charging,
                active: online,
                full,
                level: level.unwrap_or(0),
            };
            let name = d["name"].as_str().map(str::trim).filter(|s| !s.is_empty() && *s != key);
            let kind = d["kind"].as_str().map(str::trim).filter(|s| !s.is_empty());
            let log = self.devices.entry(key.to_owned()).or_default();
            let mut renamed = false;
            if let Some(name) = name {
                if log.name.as_deref() != Some(name) {
                    log.name = Some(name.to_owned());
                    renamed = true;
                }
            }
            if let Some(kind) = kind {
                if log.kind.as_deref() != Some(kind) {
                    log.kind = Some(kind.to_owned());
                    renamed = true;
                }
            }
            observe_live(log, obs, now, &mut urgent);
            urgent |= renamed;
        }
        if urgent {
            self.urgent = true;
        }
        self.dirty = true;
        self.prune(now);
    }

    fn prune(&mut self, now: f64) {
        for log in self.devices.values_mut() {
            log.sessions.retain(|s| now - s.end <= RETENTION_SECS);
            if log.open.as_ref().is_some_and(|s| now - s.end > SESSION_GAP && now - log.last_t > SESSION_GAP) {
                let mut urgent = false;
                let end = log.last_t;
                finalize(log, end, &mut urgent);
            }
        }
    }

    pub fn load(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else {
            return Self::default();
        };
        let mut store: Self = serde_json::from_slice(&bytes).unwrap_or_default();
        store.version = default_version();
        store.dirty = false;
        store.urgent = false;
        store.saved_at = 0.0;
        store
    }

    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let bytes = serde_json::to_vec(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, &bytes)?;
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(path);
            std::fs::rename(&tmp, path)?;
        }
        Ok(())
    }

    /// Seconds until empty from active-use sessions for this device (including wireless/wired
    /// sibling keys sharing the same receiver VID).
    pub fn discharge_eta(&self, key: &str, level: u8) -> Option<f64> {
        if level == 0 {
            return Some(0.0);
        }
        let sessions = self.sessions_for(key, "discharge");
        if sessions.is_empty() {
            return None;
        }
        let n = sessions.len();
        let mut bands: Vec<Vec<(f64, f64)>> = vec![Vec::new(); 100];
        let mut all: Vec<(f64, f64)> = Vec::new();
        let mut total_drop = 0.0;
        let mut total_time = 0.0;
        for (idx, s) in sessions.iter().enumerate() {
            let w = 1.0 + 0.6 * if n > 1 { idx as f64 / (n - 1) as f64 } else { 0.5 };
            let mut pts: Vec<(f64, f64)> = s
                .points
                .iter()
                .filter(|p| p[0].is_finite() && p[1].is_finite())
                .map(|p| (p[0], p[1]))
                .collect();
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            for pair in pts.windows(2) {
                let (t1, l1) = pair[0];
                let (t2, l2) = pair[1];
                let dt = t2 - t1;
                let dl = l1 - l2;
                if dt <= 0.0 || dl < 1.0 || l1 > 100.0 || l2 < 0.0 {
                    continue;
                }
                // Skip the leading full-charge plateau: 100 -> 99 after hours on a dock is not drain.
                if l1 >= 100.0 {
                    continue;
                }
                let per = dt / dl;
                if !per.is_finite() || per <= 0.0 {
                    continue;
                }
                let lo = l2.round().clamp(0.0, 99.0) as usize;
                let hi = (l1.round().clamp(0.0, 100.0) as usize).min(100);
                if lo >= hi {
                    continue;
                }
                total_drop += (hi - lo) as f64;
                total_time += dt;
                for band in lo..hi {
                    bands[band].push((per, w));
                    all.push((per, w));
                }
            }
        }
        if total_drop < 3.0 || total_time < 300.0 || all.is_empty() {
            return None;
        }
        let curve = robust_curve(&bands, &all)?;
        let eta: f64 = curve[..(level as usize).min(100)].iter().sum();
        (eta.is_finite() && eta > 0.0).then(|| eta.clamp(60.0, 60.0 * 86400.0))
    }

    /// Seconds until 100% from wall-clock charging sessions for this device.
    pub fn charge_eta(&self, key: &str, level: u8) -> Option<f64> {
        if level >= 100 {
            return None;
        }
        let sessions = self.sessions_for(key, "charge");
        if sessions.is_empty() {
            return None;
        }
        let n = sessions.len();
        let mut bands: Vec<Vec<(f64, f64)>> = vec![Vec::new(); 100];
        let mut all: Vec<(f64, f64)> = Vec::new();
        let mut total_gain = 0.0;
        let mut total_time = 0.0;
        for (idx, s) in sessions.iter().enumerate() {
            let w = 1.0 + 0.6 * if n > 1 { idx as f64 / (n - 1) as f64 } else { 0.5 };
            let mut pts: Vec<(f64, f64)> = s
                .points
                .iter()
                .filter(|p| p[0].is_finite() && p[1].is_finite())
                .map(|p| (p[0], p[1]))
                .collect();
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            for pair in pts.windows(2) {
                let (t1, l1) = pair[0];
                let (t2, l2) = pair[1];
                let dt = t2 - t1;
                let dl = l2 - l1;
                if dt <= 0.0 || dl < 1.0 || l1 < 0.0 || l2 > 100.0 {
                    continue;
                }
                // ADC spikes jump many percent in seconds; the real charge sits at a flat level.
                if dl > 8.0 || (dl > 1.0 && dt / dl < 5.0) {
                    continue;
                }
                let per = dt / dl;
                if !per.is_finite() || per <= 0.0 {
                    continue;
                }
                let lo = l1.round().clamp(0.0, 99.0) as usize;
                let hi = (l2.round().clamp(0.0, 100.0) as usize).min(100);
                if lo >= hi {
                    continue;
                }
                total_gain += (hi - lo) as f64;
                total_time += dt;
                for band in lo..hi {
                    bands[band].push((per, w));
                    all.push((per, w));
                }
            }
        }
        if total_gain < 5.0 || total_time < 120.0 || all.is_empty() {
            return None;
        }
        let curve = robust_curve(&bands, &all)?;
        let eta: f64 = curve[(level as usize).min(99)..].iter().sum();
        (eta.is_finite() && eta > 0.0).then(|| eta.clamp(60.0, 24.0 * 3600.0))
    }

    /// Last human-readable name seen in status.json for this key (or its mouse sibling).
    pub fn name_for(&self, key: &str) -> Option<&str> {
        self.meta_for(key, |l| l.name.as_deref())
    }

    /// Last device kind seen in status.json for this key (or its mouse sibling).
    pub fn kind_for(&self, key: &str) -> Option<&str> {
        self.meta_for(key, |l| l.kind.as_deref())
    }

    fn meta_for(&self, key: &str, get: impl Fn(&DeviceLog) -> Option<&str>) -> Option<&str> {
        if let Some(v) = self.devices.get(key).and_then(&get) {
            return Some(v);
        }
        let group = crate::devices::device_group_key(key);
        self.devices
            .iter()
            .filter(|(k, _)| crate::devices::device_group_key(k) == group)
            .filter_map(|(_, log)| get(log))
            .next()
    }

    fn sessions_for(&self, key: &str, kind: &str) -> Vec<Session> {
        let group = crate::devices::device_group_key(key);
        let mut out: Vec<Session> = Vec::new();
        for (k, log) in &self.devices {
            if crate::devices::device_group_key(k) != group {
                continue;
            }
            out.extend(log.sessions.iter().filter(|s| s.kind == kind).cloned());
            if let Some(open) = log.open.as_ref().filter(|s| s.kind == kind) {
                out.push(open.clone());
            }
        }
        out.sort_by(|a, b| a.start.total_cmp(&b.start));
        out
    }
}

/// Per-percent seconds for every band: start from the global weighted median, discard
/// stuck/outlier samples (a device parked at one level for hours, or a jump in seconds),
/// then take each band's own median clamped around the global rate.
fn robust_curve(bands: &[Vec<(f64, f64)>], all: &[(f64, f64)]) -> Option<[f64; 100]> {
    let med = weighted_median(all)?;
    let lo_ok = med / 6.0;
    let hi_ok = med * 6.0;
    // Global seconds per percent: weighted mean of the clean samples (mean keeps real
    // band-to-band variation, while stuck/jump outliers outside 6x median are dropped).
    let mut sw = 0.0;
    let mut swp = 0.0;
    for (per, w) in all.iter().copied() {
        if per >= lo_ok && per <= hi_ok && w > 0.0 {
            sw += w;
            swp += w * per;
        }
    }
    let fallback = if sw > 0.0 { swp / sw } else { med };
    let mut curve = [fallback; 100];
    for (band, samples) in bands.iter().enumerate() {
        let clean: Vec<(f64, f64)> = samples
            .iter()
            .copied()
            .filter(|(per, _)| *per >= lo_ok && *per <= hi_ok)
            .collect();
        if let Some(v) = weighted_median(&clean) {
            curve[band] = v.clamp(fallback / 4.0, fallback * 4.0);
        }
    }
    Some(curve)
}

fn weighted_median(samples: &[(f64, f64)]) -> Option<f64> {
    let mut v: Vec<(f64, f64)> = samples
        .iter()
        .copied()
        .filter(|(x, w)| x.is_finite() && *x > 0.0 && w.is_finite() && *w > 0.0)
        .collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = v.iter().map(|p| p.1).sum();
    if !(total > 0.0) {
        return Some(v[v.len() / 2].0);
    }
    let mut acc = 0.0;
    for (x, w) in &v {
        acc += *w;
        if acc >= total / 2.0 {
            return Some(*x);
        }
    }
    v.last().map(|p| p.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day_seg(rows: &[(f64, f64, f64, u64)]) -> Value {
        let mut arr = Vec::new();
        for (s, e, l, f) in rows {
            arr.push(Value::from(*s));
            arr.push(Value::from(*e));
            arr.push(Value::from(*l));
            arr.push(Value::from(*f));
        }
        serde_json::json!({"devices":{"mouse:01": arr}})
    }

    #[test]
    fn learns_percent_curves_from_backfilled_sessions() {
        // Two charge cycles: charge 20 -> 100 at 60 s/% (4800 s), then discharge 100 -> 40
        // at 30 s/% active.  The mouse-like device alternates online/asleep while discharging.
        let mut store = BatterySessions::default();
        let mut rows = Vec::new();
        // Charge: 20 -> 100, 60 s per percent, contiguous one-minute segments.
        for level in 20..100 {
            rows.push((1000.0 + (level - 20) as f64 * 60.0, 1060.0 + (level - 20) as f64 * 60.0, level as f64, 7));
        }
        // Discharge: 100 -> 40 at 30 s/%, alternating 20 s online / 20 s asleep.
        let mut t = 10000.0;
        for level in (41..=100).rev() {
            rows.push((t, t + 20.0, level as f64, 5)); // online + known
            t += 20.0;
            if level > 40 {
                rows.push((t, t + 20.0, level as f64, 20)); // asleep + known cached reading
                t += 20.0;
                rows.push((t, t + 10.0, level as f64, 5));
                t += 10.0;
            }
        }
        let day = day_seg(&rows);
        store.backfill_day_history(&day, t + 10.0);
        let disp = store.discharge_eta("mouse:01", 80).unwrap();
        assert!((disp - 80.0 * 30.0).abs() < 600.0, "discharge eta={disp}");
        let charge = store.charge_eta("mouse:01", 80).unwrap();
        assert!((charge - 20.0 * 60.0).abs() < 300.0, "charge eta={charge}");
        assert!(store.charge_eta("mouse:01", 50).unwrap() > store.charge_eta("mouse:01", 80).unwrap());
        assert!(store.discharge_eta("mouse:01", 80).unwrap() > store.discharge_eta("mouse:01", 40).unwrap());
    }

    #[test]
    fn skips_full_charge_plateau_and_uses_sibling_keys() {
        let mut store = BatterySessions::default();
        let day = serde_json::json!({"devices":{
            "pulsar:3554f50d":[
                1000.0, 4600.0, 100.0, 20,   // 1 h asleep at full, not drain
                4600.0, 5560.0, 100.0, 5,    // 16 min active at 100, not drain
                5560.0, 5560.0, 99.0, 5,
                5560.0, 6160.0, 99.0, 5,     // 10 min per percent
                6160.0, 6160.0, 98.0, 5,
                6160.0, 6760.0, 98.0, 5,
                6760.0, 6760.0, 97.0, 5,
                6760.0, 7360.0, 97.0, 5,
                7360.0, 7360.0, 96.0, 5
            ]
        }});
        store.backfill_day_history(&day, 7360.0);
        let eta = store.discharge_eta("lamzu:3554f510", 96).unwrap();
        assert!((eta - 96.0 * 600.0).abs() < 1.0, "eta={eta}");
    }

    #[test]
    fn no_prediction_without_enough_evidence() {
        let mut store = BatterySessions::default();
        let day = serde_json::json!({"devices":{"x":[1000.0,1060.0,90.0,1, 1060.0,1120.0,89.0,1]}});
        store.backfill_day_history(&day, 1120.0);
        assert!(store.discharge_eta("x", 89).is_none());
        assert!(store.charge_eta("x", 50).is_none());
    }

    #[test]
    fn syncs_new_day_history_tail_after_restart() {
        let mut store = BatterySessions::default();
        let day1 = serde_json::json!({"devices":{"mouse:01":[
            1000.0, 1600.0, 90.0, 5,
            1600.0, 2200.0, 89.0, 5,
            2200.0, 2800.0, 88.0, 5
        ]}});
        store.backfill_day_history(&day1, 2800.0);
        let day2 = serde_json::json!({"devices":{"mouse:01":[
            1000.0, 1600.0, 90.0, 5,
            1600.0, 2200.0, 89.0, 5,
            2200.0, 2800.0, 88.0, 5,
            2800.0, 3400.0, 87.0, 5
        ]}});
        store.sync_day_history(&day2);
        let eta = store.discharge_eta("mouse:01", 87).unwrap();
        assert!((eta - 87.0 * 600.0).abs() < 1.0, "eta={eta}");
        let charge = store.charge_eta("mouse:01", 50);
        assert!(charge.is_none());
    }

    #[test]
    fn remembers_device_names_and_applies_them_to_siblings() {
        let mut store = BatterySessions::default();
        let status = serde_json::json!({"running":true,"devices":[
            {"key":"pulsar:3554f50d","name":"Lamzu Atlantis V2 (2.4 GHz)","kind":"mouse","level":80,"online":true,"charging":false,"charging_known":true}
        ]});
        store.ingest_live(&status, 100.0);
        assert_eq!(store.name_for("pulsar:3554f50d"), Some("Lamzu Atlantis V2 (2.4 GHz)"));
        assert_eq!(store.name_for("lamzu:3554f510"), Some("Lamzu Atlantis V2 (2.4 GHz)"));
        assert_eq!(store.kind_for("lamzu:3554f510"), Some("mouse"));
        // Names survive a save/load round trip.
        let path = std::env::temp_dir().join("smooth-sessions-name-test.json");
        store.save(&path).unwrap();
        let loaded = BatterySessions::load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded.name_for("pulsar:3554f50d"), Some("Lamzu Atlantis V2 (2.4 GHz)"));
    }

    #[test]
    fn ignores_jitter_rise_and_stuck_bands() {
        let mut store = BatterySessions::default();
        // 90 -> 88 at 600 s/% active, then a small upward jitter to 89 (not a new cycle),
        // then a stuck level that would otherwise dominate the average.
        let day = serde_json::json!({"devices":{
            "pulsar:3554f50d":[
                1000.0, 1600.0, 90.0, 5,
                1600.0, 2200.0, 89.0, 5,
                2200.0, 2800.0, 88.0, 5,
                2800.0, 3200.0, 89.0, 5,
                3200.0, 83000.0, 88.0, 5,
                83000.0, 83600.0, 87.0, 5
            ]
        }});
        store.backfill_day_history(&day, 83600.0);
        let eta = store.discharge_eta("lamzu:3554f510", 88).unwrap();
        // 600 s/% learned; the 10-hour stay at 87% is rejected as an outlier and the
        // 89% jitter does not split the session.
        assert!((eta - 88.0 * 600.0).abs() < 88.0 * 60.0, "eta={eta}");
    }

}
