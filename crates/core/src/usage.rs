//! How much of an AI plan is used up, read from what the tools leave on this PC.
use crate::config::{Ai, Number, Seat};
use crate::date::{Date, DAY};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// What is limited, when it is not simply everything: a model, a feature.
    pub label: String,
    /// Per cent.
    pub used: f32,
    /// Unix seconds; 0 when nobody said.
    pub resets_at: i64,
    pub length: i64,
}

/// One account somewhere.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Stays the same from one reading to the next, whoever did the reading.
    pub id: String,
    pub name: String,
    /// Whose service it is; may be the same as the name.
    pub maker: String,
    pub windows: Vec<Window>,
    /// When the numbers were written, Unix seconds.
    pub seen: i64,
    /// How often a limit can still be reset by hand.
    pub spare: u32,
}

/// Something worth telling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    NearlyOut,
    Fresh,
}
const NEARLY: f32 = 90.0;

/// What happened between two readings of the same limit, in per cent.
pub fn turn(was: f32, is: f32) -> Option<Turn> {
    match (was >= NEARLY, is >= NEARLY) {
        (false, true) => Some(Turn::NearlyOut),
        (true, false) if is < was / 2.0 => Some(Turn::Fresh),
        _ => None,
    }
}

impl Window {
    /// The window as of `now`: after its reset nothing is used.
    pub fn current(&self, now: i64) -> Window {
        let over = self.resets_at > 0 && now >= self.resets_at;
        Window { used: if over { 0.0 } else { self.used }, ..self.clone() }
    }
    /// How much of its time has gone by, 0–1.
    pub fn gone(&self, now: i64) -> Option<f32> {
        let left = self.resets_at - now;
        (self.length > 0 && left > 0 && left <= self.length).then_some(1.0 - left as f32 / self.length as f32)
    }
    /// In how many seconds it will be used up, if things go on like this and that is before the reset.
    pub fn runs_out(&self, now: i64) -> Option<i64> {
        let left = self.resets_at - now;
        let gone = self.length - left;
        // The first moments of a window say little about the rest.
        if left <= 0 || gone <= self.length / 20 || self.used <= 1.0 {
            return None;
        }
        let empty = ((100.0 - self.used) * gone as f32 / self.used) as i64;
        (empty < left).then_some(empty.max(0))
    }
}

impl Plan {
    /// The one number that stands for the whole plan.
    pub fn main(&self, which: Number, now: i64) -> Option<Window> {
        // A limit on everything says more than one on a single model.
        let whole: Vec<_> = self.windows.iter().filter(|w| w.label.is_empty()).collect();
        let from = if whole.is_empty() { self.windows.iter().collect() } else { whole };
        let from = from.into_iter().map(|w| w.current(now));
        match which {
            Number::Fullest => from.max_by(|a, b| a.used.total_cmp(&b.used)),
            Number::Session => from.min_by_key(|w| w.length),
            Number::Week => from.min_by_key(|w| (w.length - 7 * DAY).abs()),
        }
    }
    /// Primary limit for the bar plus a secondary distinct window (e.g. 5h inside 7d) if present.
    pub fn pair(&self, which: Number, now: i64) -> Option<(Window, Option<Window>)> {
        let whole: Vec<_> = self.windows.iter().filter(|w| w.label.is_empty()).collect();
        let from = if whole.is_empty() { self.windows.iter().collect() } else { whole };
        let cur: Vec<Window> = from.into_iter().map(|w| w.current(now)).collect();
        let primary = self.main(which, now)?;
        let secondary = cur
            .into_iter()
            .filter(|w| (w.length != primary.length && (w.length > 0 || primary.length > 0)) || w.label != primary.label)
            .min_by_key(|w| {
                if primary.length >= 2 * DAY {
                    w.length
                } else {
                    (w.length - 7 * DAY).abs()
                }
            });
        Some((primary, secondary))
    }
}

/// Where each account is shown. Unless told otherwise, the first account of each of the first three
/// services is on the bar.
pub fn seats(cfg: &Ai, plans: &[Plan]) -> Vec<Seat> {
    let mut makers: Vec<&str> = vec![];
    plans
        .iter()
        .map(|p| {
            let first = !makers.contains(&p.maker.as_str());
            if first {
                makers.push(&p.maker);
            }
            cfg.accounts.get(&p.id).copied().unwrap_or(if first && makers.len() <= 3 { Seat::Bar } else { Seat::Panel })
        })
        .collect()
}

/// The same account can be read in more than one way: keep the newest numbers, in the order of first sight.
pub fn merge(all: Vec<Plan>) -> Vec<Plan> {
    let mut out: Vec<Plan> = vec![];
    for p in all {
        match out.iter_mut().find(|o| o.id == p.id) {
            Some(o) if p.seen > o.seen => *o = p,
            Some(_) => {}
            None => out.push(p),
        }
    }
    out
}

fn num(v: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|k| v.get(k)).and_then(|x| x.as_f64().or_else(|| x.as_str()?.parse().ok())).filter(|n| n.is_finite())
}

/// Percentages are drawn as f32; a finite f64 can still overflow that type.
fn percentage(v: &Value, keys: &[&str]) -> Option<f32> {
    num(v, keys).map(|n| n as f32).filter(|n| n.is_finite())
}
/// Whole seconds, within reason: what is read may be anything.
fn secs(n: f64) -> i64 {
    n.clamp(0.0, 1e11) as i64
}
fn length(minutes: Option<f64>) -> i64 {
    secs(minutes.unwrap_or(0.0) * 60.0)
}
/// A moment as Unix seconds, or written out: `2026-12-26T17:50:51.000Z`.
fn moment(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_f64() {
        // Some count in thousandths.
        return Some(secs(if n > 1e11 { n / 1000.0 } else { n }));
    }
    let s = v.as_str()?;
    let day = Date::parse(s.get(..10)?)?;
    let part = |r: std::ops::Range<usize>| s.get(r).and_then(|x| x.parse::<i64>().ok());
    let mut t = day.days() * DAY;
    if s.len() > 10 {
        t += part(11..13)? * 3600 + part(14..16)? * 60 + part(17..19).unwrap_or(0);
    }
    // `+02:00` at the end.
    let zone = s.len().checked_sub(6).and_then(|i| s.get(i..)).filter(|z| s.len() > 19 && z.starts_with(['+', '-']) && z.as_bytes()[3] == b':');
    if let Some(z) = zone {
        let away = z.get(1..3)?.parse::<i64>().ok()? * 3600 + z.get(4..6)?.parse::<i64>().ok()? * 60;
        t -= if z.starts_with('-') { -away } else { away };
    }
    Some(t)
}

/// What Claude Code passes to a status line command on stdin.
pub fn claude(json: &str, seen: i64) -> Option<Plan> {
    let v: Value = serde_json::from_str(json).ok()?;
    let limits = v.get("rate_limits")?;
    let win = |k: &str, length: i64| {
        let w = limits.get(k)?;
        Some(Window { label: String::new(), used: percentage(w, &["used_percentage"])?, resets_at: secs(num(w, &["resets_at"])?), length })
    };
    let windows: Vec<_> = [win("five_hour", 5 * 3600), win("seven_day", 7 * DAY)].into_iter().flatten().collect();
    (!windows.is_empty()).then(|| Plan { id: "claude".into(), name: "Claude".into(), maker: "Claude".into(), windows, seen, spare: 0 })
}

/// The last limits recorded in a Codex session file (one JSON object per line).
pub fn codex(jsonl: &str, fallback_seen: i64) -> Option<Plan> {
    jsonl.lines().rev().filter(|l| l.contains("rate_limits")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        let limits = v.pointer("/payload/rate_limits").or_else(|| v.get("rate_limits"))?;
        let line_seen = v.get("timestamp").and_then(moment).unwrap_or(fallback_seen);
        let mut windows = vec![];
        for k in ["primary", "secondary"] {
            let Some(w) = limits.get(k).filter(|w| w.is_object()) else { continue };
            let long = num(w, &["window_minutes", "windowDurationMins"]).map(|m| length(Some(m))).unwrap_or(if k == "primary" { 5 * 3600 } else { 7 * DAY });
            let resets_at = num(w, &["resets_at", "resetsAt", "reset_at"]).map(secs).or_else(|| num(w, &["resets_in_seconds"]).map(|t| line_seen + secs(t)))?;
            windows.push(Window { label: String::new(), used: percentage(w, &["used_percent", "usedPercent"])?, resets_at, length: long });
        }
        (!windows.is_empty()).then(|| Plan { id: "codex".into(), name: "Codex".into(), maker: "Codex".into(), windows, seen: line_seen, spare: 0 })
    })
}

/// Compares actual `rate_limits` timestamps across Codex session files rather than file mtimes.
pub fn newest_codex<T>(files: &[(i64, T)], read: impl Fn(&T) -> Option<Vec<u8>>) -> Option<Plan> {
    let mut best: Option<Plan> = None;
    for (at, file) in files {
        let Some(bytes) = read(file) else { continue };
        let Some(p) = codex(&String::from_utf8_lossy(&bytes), *at) else { continue };
        if best.as_ref().is_none_or(|b| p.seen > b.seen) {
            best = Some(p);
        }
    }
    best
}

/// Parses a JSON-RPC `account/rateLimits/read` response from `codex app-server`.
pub fn codex_rpc(json: &str, seen: i64) -> Option<Plan> {
    let v: Value = serde_json::from_str(json).ok()?;
    let limits = v
        .pointer("/result/rateLimitsByLimitId/codex")
        .or_else(|| v.pointer("/result/rateLimits"))
        .or_else(|| v.pointer("/rateLimitsByLimitId/codex"))
        .or_else(|| v.get("rateLimits"))?;
    let mut windows = vec![];
    for k in ["primary", "secondary"] {
        let Some(w) = limits.get(k).filter(|w| w.is_object()) else { continue };
        let Some(used) = percentage(w, &["usedPercent", "used_percent"]) else { continue };
        let Some(resets_at) = num(w, &["resetsAt", "resets_at"]).map(secs) else { continue };
        if !(0.0..=100.0).contains(&used) || (seen > 0 && resets_at <= seen) {
            continue;
        }
        let mins = num(w, &["windowDurationMins", "window_minutes"]).unwrap_or(if k == "primary" { 300.0 } else { 10080.0 });
        let label = match mins.round() as i64 {
            300 => "5h",
            10080 => "7d",
            _ => "",
        };
        windows.push(Window { label: label.into(), used, resets_at, length: length(Some(mins)) });
    }
    (!windows.is_empty()).then(|| Plan { id: "codex".into(), name: "Codex".into(), maker: "Codex".into(), windows, seen, spare: 0 })
}

/// Canonicalizes provider IDs for known bridge JSON files so `merge()` deduplicates them cleanly.
pub fn normalize_provider_id(p: &mut Plan, source: &str) {
    let s = source.to_ascii_lowercase().replace('\\', "/");
    if s.ends_with("/smoothcodex/limits.json") || (s.contains("/smoothcodex/") && p.name.eq_ignore_ascii_case("codex")) {
        p.id = "codex".into();
        p.maker = "Codex".into();
        p.name = "Codex".into();
    } else if s.ends_with("/smoothantigravity/limits.json") {
        gravity_label(p);
        match p.name.as_str() {
            "Gemini" => p.id = "agy:Gemini Models".into(),
            "Claude + GPT" => p.id = "agy:Claude and GPT models".into(),
            _ => {}
        }
        p.maker = "Antigravity".into();
    }
}

/// One of the files in which T3 Code keeps what it knows about a provider.
pub fn t3(json: &str) -> Option<Plan> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
    if v.get("enabled").and_then(Value::as_bool) == Some(false) {
        return None;
    }
    let limits = v.get("usageLimits")?;
    let windows: Vec<_> = limits
        .get("windows")?
        .as_array()?
        .iter()
        .filter_map(|w| {
            let label = w.get("label").and_then(Value::as_str).unwrap_or_default();
            Some(Window {
                label: if ["", "Session", "Weekly", "Monthly", "Overall"].contains(&label) { String::new() } else { label.into() },
                used: num(w, &["usedPercent"])? as f32,
                resets_at: w.get("resetsAt").and_then(moment).unwrap_or(0),
                length: length(num(w, &["windowDurationMins"])),
            })
        })
        .collect();
    let (driver, instance) = (text("driver"), text("instanceId"));
    let maker = match driver {
        "claudeAgent" => "Claude".into(),
        "opencode" => "OpenCode".into(),
        d => crate::i18n::capital(d),
    };
    let id = match instance {
        "claudeAgent" => "claude",
        "" => driver,
        i => i,
    };
    if windows.is_empty() || id.is_empty() {
        return None;
    }
    Some(Plan {
        id: id.into(),
        name: if text("displayName").is_empty() { maker.clone() } else { text("displayName").into() },
        maker,
        windows,
        seen: limits.get("checkedAt").and_then(moment).unwrap_or(0),
        spare: limits.pointer("/resetCredits/availableCount").and_then(Value::as_u64).unwrap_or(0) as u32,
    })
}

/// Numbers somebody writes down for us: one account, a list of them, or `{"accounts": […]}`.
/// `{"name": "…", "windows": [{"label": "…", "used": 42, "of": 100, "resets_at": …, "minutes": 10080}]}`
pub fn gravity_label(p: &mut Plan) {
    match p.name.as_str() {
        "Antigravity" | "Antigravity - Gemini Models" => p.name = "Gemini".into(),
        "Antigravity - Claude and GPT models" => p.name = "Claude + GPT".into(),
        _ => return,
    }
    p.maker = "Antigravity".into();
}

pub fn gravity(json: &str, seen: i64) -> Vec<Plan> {
    let Ok(data) = serde_json::from_str::<Value>(json) else {return vec![]};
    let groups = data.pointer("/command/data/groups").or_else(|| data.get("groups"));
    groups.and_then(Value::as_array).into_iter().flatten().filter_map(|g| {
        let group = g.get("name")?.as_str()?;
        let windows: Vec<_> = g.get("buckets")?.as_array()?.iter().filter_map(|b| {
            let left = num(b,&["remaining_fraction","remainingFraction"])?;
            if !(0.0..=1.0).contains(&left) || b["disabled"] == true {return None}
            let tag = format!("{} {} {}",b["window"],b["id"],b["name"]).to_lowercase();
            let (label,length) = if tag.contains("weekly") || tag.contains("7d") {("7d",7*DAY)}
                else if tag.contains("5h") || tag.contains("five_hour") || tag.contains("five-hour") {("5h",18000)}
                else if tag.contains("daily") || tag.contains("24h") {("24h",DAY)}
                else {(b["name"].as_str().unwrap_or(""),0)};
            Some(Window{label:label.into(),used:((1.0-left)*100.0) as f32,length,
                resets_at:b.get("reset_time").or_else(||b.get("resetTime")).and_then(moment).unwrap_or(0)})
        }).collect();
        if windows.is_empty(){return None}
        let mut p=Plan{id:format!("agy:{group}"),name:format!("Antigravity - {group}"),maker:"Antigravity".into(),windows,seen,spare:0};
        gravity_label(&mut p);
        Some(p)
    }).collect()
}

pub fn own(json: &str, from: &str, seen: i64) -> Vec<Plan> {
    if let Some(p) = t3(json) {
        return vec![p];
    }
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    let list = match v.get("accounts").unwrap_or(&v) {
        Value::Array(a) => a.clone(),
        one => vec![one.clone()],
    };
    let plan = |v: &Value| {
        let name = v.get("name")?.as_str()?.to_string();
        let one = |w: &Value| {
            let of = num(w, &["of"]).filter(|o| *o > 0.0).unwrap_or(100.0);
            Some(Window {
                label: w.get("label").and_then(Value::as_str).unwrap_or_default().into(),
                used: (num(w, &["used"])? / of * 100.0).clamp(0.0, 100.0) as f32,
                resets_at: w.get("resets_at").and_then(moment).unwrap_or(0),
                length: length(num(w, &["minutes"])),
            })
        };
        let windows: Vec<_> = v.get("windows")?.as_array()?.iter().filter_map(one).collect();
        let seen = v.get("seen").and_then(moment).unwrap_or(seen);
        (!windows.is_empty()).then(|| Plan { id: format!("{from}#{name}"), maker: name.clone(), name, windows, seen, spare: 0 })
    };
    list.iter().filter_map(plan).collect()
}

/// Token spend for one chat on one local civil day.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatDay {
    pub day: Date,
    pub service: String,
    pub chat_id: String,
    pub title: String,
    pub model: String,
    /// Fresh uncached input tokens (for Claude includes cache-creation tokens).
    pub input: u64,
    pub output: u64,
    /// Cache read / cached input tokens.
    pub cached: u64,
}

impl ChatDay {
    pub fn active(&self) -> u64 {
        self.input.saturating_add(self.output)
    }
    pub fn total(&self) -> u64 {
        self.active().saturating_add(self.cached)
    }
}

/// Aggregated 7-day token history across local AI assistants.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    pub rows: Vec<ChatDay>,
}

fn service_rank(name: &str) -> (u8, &str) {
    let r = match name {
        "Codex" => 0,
        "Antigravity" => 1,
        "Claude" => 2,
        "OpenCode" => 3,
        _ => 4,
    };
    (r, name)
}

impl History {
    pub fn services(&self, today: Date) -> Vec<String> {
        let min_day = today.add(-6);
        let mut set: Vec<String> = vec![];
        for r in &self.rows {
            if r.day >= min_day && r.day <= today && (r.active() > 0 || r.cached > 0) && !set.contains(&r.service) {
                set.push(r.service.clone());
            }
        }
        set.sort_by(|a, b| service_rank(a).cmp(&service_rank(b)));
        set
    }
    pub fn day_service_totals(&self, day: Date, filter: &str) -> Vec<(String, u64)> {
        let mut map: std::collections::BTreeMap<String, u64> = Default::default();
        for r in &self.rows {
            if r.day == day && (filter.is_empty() || r.service == filter) && r.active() > 0 {
                *map.entry(r.service.clone()).or_default() += r.active();
            }
        }
        let mut out: Vec<(String, u64)> = map.into_iter().collect();
        out.sort_by(|a, b| service_rank(&a.0).cmp(&service_rank(&b.0)));
        out
    }
    pub fn day_totals(&self, day: Date, filter: &str) -> (u64, u64) {
        self.rows
            .iter()
            .filter(|r| r.day == day && (filter.is_empty() || r.service == filter))
            .fold((0u64, 0u64), |acc, r| (acc.0.saturating_add(r.active()), acc.1.saturating_add(r.cached)))
    }
    pub fn week_totals(&self, today: Date, filter: &str) -> (u64, u64) {
        let min_day = today.add(-6);
        self.rows
            .iter()
            .filter(|r| r.day >= min_day && r.day <= today && (filter.is_empty() || r.service == filter))
            .fold((0u64, 0u64), |acc, r| (acc.0.saturating_add(r.active()), acc.1.saturating_add(r.cached)))
    }
    pub fn day_chats(&self, day: Date, filter: &str) -> Vec<&ChatDay> {
        let mut out: Vec<&ChatDay> = self
            .rows
            .iter()
            .filter(|r| r.day == day && (filter.is_empty() || r.service == filter) && (r.active() > 0 || r.cached > 0))
            .collect();
        out.sort_by(|a, b| b.active().cmp(&a.active()).then_with(|| b.cached.cmp(&a.cached)).then_with(|| a.title.cmp(&b.title)));
        out
    }
}

/// Compact token formatter: `840`, `12.4K`, `340K`, `4.2M`, `120M`, `1.2B`.
pub fn fmt_tokens(n: u64) -> String {
    if n < 1_000 {
        n.to_string()
    } else if n < 100_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else if n < 1_000_000 {
        format!("{:.0}K", n as f64 / 1_000.0)
    } else if n < 100_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n < 1_000_000_000 {
        format!("{:.0}M", n as f64 / 1_000_000.0)
    } else {
        format!("{:.1}B", n as f64 / 1_000_000_000.0)
    }
}

/// Short, single-line title cleaned of leading Markdown markers and whitespace.
pub fn clean_title(raw: &str, max_chars: usize) -> String {
    let line = raw
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("<USER_REQUEST>") && !l.starts_with("<environment_context>") && !l.starts_with("<CONTEXT_SUMMARY>"))
        .unwrap_or("");
    let stripped = line.trim_start_matches(|c: char| matches!(c, '#' | '-' | '*' | '>' | ' ' | '\t'));
    let mut collapsed = String::with_capacity(stripped.len());
    let mut prev_space = false;
    for ch in stripped.chars() {
        if ch.is_whitespace() {
            if !prev_space && !collapsed.is_empty() {
                collapsed.push(' ');
                prev_space = true;
            }
        } else {
            collapsed.push(ch);
            prev_space = false;
        }
    }
    let trimmed = collapsed.trim();
    if max_chars == 0 {
        return String::new();
    }
    let count = trimmed.chars().count();
    if count <= max_chars {
        trimmed.to_string()
    } else {
        let mut s: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

fn short_id(id: &str) -> String {
    let s: String = id.chars().take(8).collect();
    if s.is_empty() { "session".into() } else { s }
}

fn path_tail(p: &str) -> Option<String> {
    p.trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .find(|s| !s.is_empty())
        .map(|s| clean_title(s, 48))
        .filter(|s| !s.is_empty())
}

fn local_day(v: &Value, tz_offset: i64) -> Option<Date> {
    Some(Date::of(moment(v)? + tz_offset))
}

fn extract_msg_text(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        let c = clean_title(s, 56);
        return (!c.is_empty()).then_some(c);
    }
    if let Some(arr) = v.as_array() {
        for item in arr {
            if let Some(t) = item.get("text").and_then(Value::as_str) {
                if !t.trim_start().starts_with("<environment_context>") && !t.trim_start().starts_with("# AGENTS.md") {
                    let c = clean_title(t, 56);
                    if !c.is_empty() {
                        return Some(c);
                    }
                }
            }
        }
    }
    None
}

fn dominant_model(by_model: &std::collections::BTreeMap<String, u64>) -> String {
    by_model.iter().max_by_key(|(_, v)| **v).map(|(k, _)| k.clone()).unwrap_or_default()
}

/// Parse a Codex session JSONL file into per-day rows for `day >= min_day`.
/// Verified on live logs: `input_tokens` includes `cached_input_tokens`, and `total_token_usage` is cumulative.
pub fn parse_codex_session(jsonl: &str, chat_id: &str, title_hint: Option<&str>, tz_offset: i64, min_day: Date) -> Vec<ChatDay> {
    use std::collections::BTreeMap;
    let mut prev_in = 0u64;
    let mut prev_cached = 0u64;
    let mut prev_out = 0u64;
    let mut cur_model = String::new();
    let mut fallback_title = title_hint.map(|t| clean_title(t, 56)).filter(|t| !t.is_empty());
    let mut cwd_title: Option<String> = None;
    let mut days: BTreeMap<Date, (u64, u64, u64, BTreeMap<String, u64>)> = BTreeMap::new();

    for line in jsonl.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let typ = v.get("type").and_then(Value::as_str).unwrap_or("");
        let payload = v.get("payload");
        match typ {
            "session_meta" => {
                if cwd_title.is_none() {
                    cwd_title = payload.and_then(|p| p.get("cwd")).and_then(Value::as_str).and_then(path_tail);
                }
            }
            "turn_context" => {
                if let Some(m) = payload.and_then(|p| p.get("model")).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    cur_model = m.to_string();
                }
            }
            "response_item" => {
                if fallback_title.is_none() {
                    if let Some(p) = payload {
                        if p.get("role").and_then(Value::as_str) == Some("user") {
                            if let Some(t) = p.get("content").and_then(extract_msg_text) {
                                fallback_title = Some(t);
                            }
                        }
                    }
                }
            }
            "event_msg" => {
                let Some(p) = payload else { continue };
                if p.get("type").and_then(Value::as_str) != Some("token_count") {
                    continue;
                }
                let Some(tot) = p.pointer("/info/total_token_usage").and_then(Value::as_object) else { continue };
                let u = |k: &str| tot.get(k).and_then(Value::as_u64).unwrap_or(0);
                let (cur_in, cur_cached, cur_out) = (u("input_tokens"), u("cached_input_tokens"), u("output_tokens"));
                if cur_in < prev_in || cur_out < prev_out {
                    // Counter reset (unexpected); treat current as new baseline without losing it.
                    prev_in = cur_in;
                    prev_cached = cur_cached;
                    prev_out = cur_out;
                    continue;
                }
                let d_in_total = cur_in.saturating_sub(prev_in);
                let d_cached = cur_cached.saturating_sub(prev_cached).min(d_in_total);
                let d_in = d_in_total.saturating_sub(d_cached);
                let d_out = cur_out.saturating_sub(prev_out);
                prev_in = cur_in;
                prev_cached = cur_cached;
                prev_out = cur_out;
                if d_in == 0 && d_out == 0 && d_cached == 0 {
                    continue;
                }
                let Some(day) = v.get("timestamp").and_then(|t| local_day(t, tz_offset)) else { continue };
                if day < min_day {
                    continue;
                }
                let e = days.entry(day).or_default();
                e.0 = e.0.saturating_add(d_in);
                e.1 = e.1.saturating_add(d_out);
                e.2 = e.2.saturating_add(d_cached);
                if !cur_model.is_empty() {
                    *e.3.entry(cur_model.clone()).or_default() += d_in.saturating_add(d_out);
                }
            }
            _ => {}
        }
    }

    let title = fallback_title.or(cwd_title).unwrap_or_else(|| short_id(chat_id));
    days.into_iter()
        .map(|(day, (input, output, cached, models))| ChatDay {
            day,
            service: "Codex".into(),
            chat_id: chat_id.to_string(),
            title: title.clone(),
            model: dominant_model(&models),
            input,
            output,
            cached,
        })
        .collect()
}

/// Parse an Antigravity `transcript.jsonl` into per-day rows for `day >= min_day`.
/// Verified on live logs: values are per-step, and `input_tokens` is uncached fresh input.
pub fn parse_antigravity_transcript(jsonl: &str, chat_id: &str, title_hint: Option<&str>, tz_offset: i64, min_day: Date) -> Vec<ChatDay> {
    use std::collections::BTreeMap;
    let mut fallback_title = title_hint.map(|t| clean_title(t, 56)).filter(|t| !t.is_empty());
    let mut days: BTreeMap<Date, (u64, u64, u64, BTreeMap<String, u64>)> = BTreeMap::new();

    for line in jsonl.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if fallback_title.is_none() && v.get("type").and_then(Value::as_str) == Some("user") {
            if let Some(t) = v.get("content").and_then(extract_msg_text) {
                fallback_title = Some(t);
            }
        }
        let d_in = v.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
        let d_out = v.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
        let d_cached = v.get("cache_read_tokens").and_then(Value::as_u64).unwrap_or(0);
        if d_in == 0 && d_out == 0 && d_cached == 0 {
            continue;
        }
        let Some(day) = v.get("created_at").and_then(|t| local_day(t, tz_offset)) else { continue };
        if day < min_day {
            continue;
        }
        let e = days.entry(day).or_default();
        e.0 = e.0.saturating_add(d_in);
        e.1 = e.1.saturating_add(d_out);
        e.2 = e.2.saturating_add(d_cached);
        if let Some(m) = v.get("model").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            *e.3.entry(m.to_string()).or_default() += d_in.saturating_add(d_out);
        }
    }

    let title = fallback_title.unwrap_or_else(|| short_id(chat_id));
    days.into_iter()
        .map(|(day, (input, output, cached, models))| ChatDay {
            day,
            service: "Antigravity".into(),
            chat_id: chat_id.to_string(),
            title: title.clone(),
            model: dominant_model(&models),
            input,
            output,
            cached,
        })
        .collect()
}

/// Parse a Claude Code `projects/**/*.jsonl` session into per-day rows for `day >= min_day`.
/// Deduplicates streamed chunks by `message.id` (taking max per field).
pub fn parse_claude_session(jsonl: &str, chat_id: &str, tz_offset: i64, min_day: Date) -> Vec<ChatDay> {
    use std::collections::BTreeMap;
    let mut fallback_title: Option<String> = None;
    let mut slug: Option<String> = None;
    // message_id -> (day, model, input, output, cached)
    let mut by_msg: BTreeMap<String, (Date, String, u64, u64, u64)> = BTreeMap::new();
    let mut anon_seq = 0u64;

    for line in jsonl.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if slug.is_none() {
            slug = v.get("slug").and_then(Value::as_str).map(|s| clean_title(s, 56)).filter(|s| !s.is_empty());
        }
        if fallback_title.is_none() && v.get("type").and_then(Value::as_str) == Some("user") {
            if let Some(t) = v.pointer("/message/content").and_then(extract_msg_text) {
                fallback_title = Some(t);
            }
        }
        let Some(usage) = v.pointer("/message/usage").and_then(Value::as_object) else { continue };
        let Some(day) = v.get("timestamp").and_then(|t| local_day(t, tz_offset)) else { continue };
        if day < min_day {
            continue;
        }
        let u = |k: &str| usage.get(k).and_then(Value::as_u64).unwrap_or(0);
        let d_in = u("input_tokens").saturating_add(u("cache_creation_input_tokens"));
        let d_out = u("output_tokens");
        let d_cached = u("cache_read_input_tokens");
        if d_in == 0 && d_out == 0 && d_cached == 0 {
            continue;
        }
        let model = v.pointer("/message/model").and_then(Value::as_str).unwrap_or("").to_string();
        let key = v
            .pointer("/message/id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| {
                anon_seq += 1;
                format!("__anon_{anon_seq}")
            });
        let entry = by_msg.entry(key).or_insert((day, model.clone(), 0, 0, 0));
        if entry.1.is_empty() && !model.is_empty() {
            entry.1 = model;
        }
        entry.2 = entry.2.max(d_in);
        entry.3 = entry.3.max(d_out);
        entry.4 = entry.4.max(d_cached);
    }

    let mut days: BTreeMap<Date, (u64, u64, u64, BTreeMap<String, u64>)> = BTreeMap::new();
    for (_, (day, model, d_in, d_out, d_cached)) in by_msg {
        let e = days.entry(day).or_default();
        e.0 = e.0.saturating_add(d_in);
        e.1 = e.1.saturating_add(d_out);
        e.2 = e.2.saturating_add(d_cached);
        if !model.is_empty() {
            *e.3.entry(model).or_default() += d_in.saturating_add(d_out);
        }
    }

    let title = fallback_title.or(slug).unwrap_or_else(|| short_id(chat_id));
    days.into_iter()
        .map(|(day, (input, output, cached, models))| ChatDay {
            day,
            service: "Claude".into(),
            chat_id: chat_id.to_string(),
            title: title.clone(),
            model: dominant_model(&models),
            input,
            output,
            cached,
        })
        .collect()
}

/// Parse an OpenCode message JSON object (v1 `storage/message/**/*.json` or SQLite `message.data`).
/// Active = `input + cache.write + output`, cached = `cache.read`.
pub fn parse_opencode_message(json: &str, chat_id: &str, title_hint: Option<&str>, tz_offset: i64, min_day: Date) -> Option<ChatDay> {
    let v: Value = serde_json::from_str(json).ok()?;
    let tokens = v.get("tokens")?.as_object()?;
    let u = |val: Option<&Value>| val.and_then(Value::as_u64).unwrap_or(0);
    let d_in = u(tokens.get("input")).saturating_add(u(tokens.get("cache").and_then(|c| c.get("write"))));
    let d_out = u(tokens.get("output"));
    let d_cached = u(tokens.get("cache").and_then(|c| c.get("read")));
    if d_in == 0 && d_out == 0 && d_cached == 0 {
        return None;
    }
    let day = v
        .pointer("/time/created")
        .or_else(|| v.pointer("/time/completed"))
        .or_else(|| v.get("created_at"))
        .and_then(|t| local_day(t, tz_offset))?;
    if day < min_day {
        return None;
    }
    let sid = v
        .get("sessionID")
        .or_else(|| v.get("session_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(chat_id);
    let model = v
        .get("modelID")
        .or_else(|| v.get("model"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let title = title_hint
        .map(|t| clean_title(t, 56))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| short_id(sid));
    Some(ChatDay {
        day,
        service: "OpenCode".into(),
        chat_id: sid.to_string(),
        title,
        model,
        input: d_in,
        output: d_out,
        cached: d_cached,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn win(used: f32, resets_at: i64, length: i64) -> Window {
        Window { label: String::new(), used, resets_at, length }
    }
    #[test]
    fn gravity_groups_keep_visible_quota_and_identity() {
        let p=gravity(r#"{"command":{"data":{"groups":[{"name":"Gemini Models","buckets":[{"window":"weekly","remainingFraction":0.65},{"disabled":true,"remaining_fraction":0.1}]},{"name":"Claude and GPT models","buckets":[{"name":"5h","remaining_fraction":0}]}]}}}"#,42);
        assert_eq!(p.len(),2);
        assert_eq!(p[0].name,"Gemini");
        assert_eq!(p[0].windows.len(),1);
        assert_eq!(p[0].windows[0].used,35.);
        assert_eq!(p[1].name,"Claude + GPT");
        assert_eq!(p[1].windows[0].used,100.);
        let mut legacy=own(r#"{"name":"Antigravity","windows":[{"used":20}]}"#,"old",1).remove(0);
        gravity_label(&mut legacy);
        assert_eq!(legacy.id,"old#Antigravity");
        assert_eq!(legacy.name,"Gemini");
    }
    #[test]
    fn reads_claude() {
        let p = claude(r#"{"model":{},"rate_limits":{"five_hour":{"used_percentage":34,"resets_at":1000},"seven_day":{"used_percentage":58.5,"resets_at":2000}}}"#, 5).unwrap();
        assert_eq!(p.windows, [win(34.0, 1000, 18000), win(58.5, 2000, 7 * DAY)]);
        assert_eq!(claude(r#"{"rate_limits":{}}"#, 0), None);
        assert_eq!(claude("nope", 0), None);
    }
    #[test]
    fn reads_the_last_codex_line() {
        let f = "{\"payload\":{\"type\":\"token_count\",\"rate_limits\":{\"primary\":{\"used_percent\":10.0,\"window_minutes\":300,\"resets_at\":50}}}}\n{\"x\":1}\n{\"payload\":{\"rate_limits\":{\"primary\":{\"used_percent\":46.0,\"window_minutes\":300,\"resets_at\":99},\"secondary\":{\"used_percent\":61.0,\"window_minutes\":10080,\"resets_in_seconds\":10}}}}\nbroken rate_limits";
        assert_eq!(codex(f, 100).unwrap().windows, [win(46.0, 99, 18000), win(61.0, 110, 7 * DAY)]);
    }
    const T3: &str = r#"{"displayName":"Work","driver":"cursor","instanceId":"cursor_work","enabled":true,"auth":{"x":1},"usageLimits":{"checkedAt":"1970-01-02T00:00:10.500Z","windows":[
        {"id":"a","kind":"monthly","label":"Other Models","usedPercent":100,"resetsAt":"1970-01-03T01:00:00.000Z","windowDurationMins":44640},
        {"id":"t","kind":"monthly","label":"Overall","usedPercent":66.6,"resetsAt":"1970-01-03T01:00:00.000Z","windowDurationMins":44640}],"resetCredits":{"availableCount":2}}}"#;
    #[test]
    fn reads_t3_code() {
        let p = t3(T3).unwrap();
        assert_eq!((p.id.as_str(), p.name.as_str(), p.maker.as_str(), p.seen, p.spare), ("cursor_work", "Work", "Cursor", DAY + 10, 2));
        assert_eq!(p.windows[1], win(66.6, 2 * DAY + 3600, 44640 * 60));
        assert_eq!(p.main(Number::Fullest, 0).unwrap().used, 66.6, "one model being used up is not the whole plan");
        assert_eq!(t3(r#"{"driver":"claudeAgent","instanceId":"claudeAgent","usageLimits":{"windows":[{"label":"Weekly","usedPercent":3}]}}"#).unwrap().id, "claude");
        for bad in ["", "[]", "{}", r#"{"driver":"x","usageLimits":{"windows":[],"unavailable":{}}}"#, &T3.replace("true", "false")] {
            assert_eq!(t3(bad), None, "{bad}");
        }
    }
    #[test]
    fn reads_what_people_write() {
        let p = own(r#"[{"name":"Budget","windows":[{"label":"Tokens","used":5,"of":20,"resets_at":"1970-01-02","minutes":60}]},{"name":"empty","windows":[]},7]"#, "f", 9);
        assert_eq!((p.len(), p[0].id.as_str(), p[0].windows[0].used, p[0].windows[0].resets_at, p[0].seen), (1, "f#Budget", 25.0, DAY, 9));
        assert_eq!(own(r#"{"accounts":[{"name":"A","windows":[{"used":300}]}]}"#, "f", 0)[0].windows[0].used, 100.0);
        assert_eq!(own(T3, "f", 0)[0].id, "cursor_work");
        assert!(own("{", "f", 0).is_empty() && own("{}", "f", 0).is_empty());
    }
    #[test]
    fn knows_moments() {
        let m = |s: &str| moment(&Value::String(s.into()));
        assert_eq!(m("1970-01-01T02:00:00+02:00"), Some(0));
        assert_eq!(m("1970-01-01T00:00:05.250Z"), Some(5));
        assert_eq!(moment(&serde_json::json!(1_700_000_000_000i64)), Some(1_700_000_000));
        assert_eq!((m("soon"), m("1970-01-01T"), m("ąęśćżźółnń")), (None, None, None));
    }
    #[test]
    fn the_newest_reading_counts() {
        let p = |id: &str, seen| Plan { id: id.into(), seen, ..Default::default() };
        let m = merge(vec![p("a", 1), p("b", 5), p("a", 3), p("b", 2)]);
        assert_eq!(m.iter().map(|p| (p.id.as_str(), p.seen)).collect::<Vec<_>>(), [("a", 3), ("b", 5)]);
    }
    #[test]
    fn one_account_of_each_service_is_on_the_bar() {
        let p = |id: &str, maker: &str| Plan { id: id.into(), maker: maker.into(), ..Default::default() };
        let all = [p("a", "A"), p("a2", "A"), p("b", "B"), p("c", "C"), p("d", "D")];
        let mut cfg = Ai::default();
        assert_eq!(seats(&cfg, &all), [Seat::Bar, Seat::Panel, Seat::Bar, Seat::Bar, Seat::Panel]);
        cfg.accounts = [("a".to_string(), Seat::Hidden), ("a2".to_string(), Seat::Bar)].into();
        assert_eq!(seats(&cfg, &all)[..2], [Seat::Hidden, Seat::Bar]);
    }
    #[test]
    fn predicts() {
        let w = win(80.0, 18000, 18000);
        assert!(w.runs_out(9000).is_some_and(|s| (s - 2250).abs() < 3));
        assert_eq!((w.current(18000).used, win(80.0, 0, 0).current(5).used), (0.0, 80.0));
        assert_eq!((w.gone(9000), w.gone(-1), w.gone(18000)), (Some(0.5), None, None));
        assert_eq!((win(30.0, 7 * DAY, 7 * DAY).runs_out(5 * DAY), win(9.0, 18000, 18000).runs_out(10), win(50.0, 0, 0).runs_out(5)), (None, None, None));
    }
    #[test]
    fn says_it_once() {
        assert_eq!([turn(89.0, 91.0), turn(91.0, 95.0), turn(95.0, 89.0), turn(95.0, 0.0), turn(0.0, 10.0)], [Some(Turn::NearlyOut), None, None, Some(Turn::Fresh), None]);
    }
    #[test]
    fn codex_session_deltas_dedup_and_uncached() {
        let j = [
            r#"{"timestamp":"2026-12-26T22:00:00.000Z","type":"session_meta","payload":{"cwd":"C:\\work\\MyApp"}}"#,
            r#"{"timestamp":"2026-12-26T22:00:01.000Z","type":"turn_context","payload":{"model":"gpt-5.4-codex"}}"#,
            r#"{"timestamp":"2026-12-26T22:00:02.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":1000,"cached_input_tokens":600,"output_tokens":100}}}}"#,
            r#"{"timestamp":"2026-12-26T22:00:03.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":1000,"cached_input_tokens":600,"output_tokens":100}}}}"#,
            r#"{"timestamp":"2026-12-27T01:00:00.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":1800,"cached_input_tokens":1100,"output_tokens":250}}}}"#,
        ]
        .join("\n");
        let rows = parse_codex_session(&j, "codex-1", None, 3 * 3600, Date::new(2026, 12, 20));
        assert_eq!(rows.len(), 1, "UTC 22:00 and 01:00 at +3h are both 2026-12-27");
        assert_eq!(rows[0].day, Date::new(2026, 12, 27));
        assert_eq!(rows[0].service, "Codex");
        assert_eq!(rows[0].title, "MyApp");
        assert_eq!(rows[0].model, "gpt-5.4-codex");
        assert_eq!((rows[0].input, rows[0].output, rows[0].cached), (700, 250, 1100));
        assert_eq!(rows[0].active(), 950);
        assert_eq!(rows[0].total(), 2050);
    }
    #[test]
    fn antigravity_transcript_per_day_and_model() {
        let j = [
            r#"{"created_at":"2026-12-26T10:00:00Z","type":"user","content":"Fix the taskbar layout"}"#,
            r#"{"created_at":"2026-12-26T10:00:05Z","model":"gemini-flash","input_tokens":200,"output_tokens":50,"cache_read_tokens":500}"#,
            r#"{"created_at":"2026-12-26T10:01:00Z","model":"gemini-pro","input_tokens":1000,"output_tokens":300,"cache_read_tokens":4000}"#,
            r#"{"created_at":"2026-12-27T01:00:00Z","model":"gemini-pro","input_tokens":400,"output_tokens":100,"cache_read_tokens":2000}"#,
        ]
        .join("\n");
        let rows = parse_antigravity_transcript(&j, "ag-1", None, 0, Date::new(2026, 12, 26));
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].title.as_str(), rows[0].model.as_str()), ("Fix the taskbar layout", "gemini-pro"));
        assert_eq!((rows[0].input, rows[0].output, rows[0].cached), (1200, 350, 4500));
        assert_eq!((rows[1].input, rows[1].output, rows[1].cached), (400, 100, 2000));
    }
    #[test]
    fn claude_session_dedup_by_message_id() {
        let j = [
            r#"{"timestamp":"2026-12-26T12:00:00Z","type":"user","slug":"alpha-run","message":{"content":[{"type":"text","text":"Audit README"}]}}"#,
            r#"{"timestamp":"2026-12-26T12:00:01Z","type":"assistant","message":{"id":"m1","model":"claude-sonnet","usage":{"input_tokens":100,"cache_creation_input_tokens":200,"cache_read_input_tokens":500,"output_tokens":40}}}"#,
            r#"{"timestamp":"2026-12-26T12:00:02Z","type":"assistant","message":{"id":"m1","model":"claude-sonnet","usage":{"input_tokens":100,"cache_creation_input_tokens":200,"cache_read_input_tokens":500,"output_tokens":120}}}"#,
        ]
        .join("\n");
        let rows = parse_claude_session(&j, "c-1", 0, Date::new(2026, 12, 20));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "Audit README");
        assert_eq!((rows[0].input, rows[0].output, rows[0].cached), (300, 120, 500));
    }
    #[test]
    fn history_queries_and_formatting() {
        let today = Date::new(2026, 12, 27);
        let h = History {
            rows: vec![
                ChatDay { day: today, service: "Antigravity".into(), chat_id: "a1".into(), title: "A".into(), model: "m".into(), input: 1000, output: 200, cached: 5000 },
                ChatDay { day: today, service: "Codex".into(), chat_id: "c1".into(), title: "B".into(), model: "m".into(), input: 3000, output: 500, cached: 9000 },
                ChatDay { day: today.add(-1), service: "Codex".into(), chat_id: "c2".into(), title: "C".into(), model: "m".into(), input: 400, output: 100, cached: 0 },
                ChatDay { day: today.add(-9), service: "Old".into(), chat_id: "o1".into(), title: "Old".into(), model: "".into(), input: 9999, output: 0, cached: 0 },
            ],
        };
        assert_eq!(h.services(today), ["Codex", "Antigravity"]);
        assert_eq!(h.day_totals(today, ""), (4700, 14000));
        assert_eq!(h.day_totals(today, "Codex"), (3500, 9000));
        assert_eq!(h.week_totals(today, ""), (5200, 14000));
        assert_eq!(h.day_chats(today, "").iter().map(|r| r.chat_id.as_str()).collect::<Vec<_>>(), ["c1", "a1"]);
        assert_eq!(h.day_service_totals(today, ""), [("Codex".into(), 3500), ("Antigravity".into(), 1200)]);
        assert_eq!(
            [fmt_tokens(840), fmt_tokens(12_400), fmt_tokens(340_000), fmt_tokens(4_200_000), fmt_tokens(120_000_000), fmt_tokens(1_200_000_000)],
            ["840", "12.4K", "340K", "4.2M", "120M", "1.2B"]
        );
        assert_eq!(clean_title("##   Hello\nworld", 20), "Hello");
        assert_eq!(clean_title("1234567890", 6), "12345…");
    }
    #[test]
    fn pair_returns_week_and_session() {
        let p = Plan {
            id: "codex".into(),
            name: "Codex".into(),
            maker: "Codex".into(),
            windows: vec![win(100.0, 1000, 5 * 3600), win(61.0, 2000, 7 * DAY)],
            seen: 0,
            spare: 0,
        };
        let (main_w, sub_w) = p.pair(Number::Week, 0).unwrap();
        assert_eq!((main_w.length, sub_w.as_ref().map(|w| w.length)), (7 * DAY, Some(5 * 3600)));
        let (main_s, sub_s) = p.pair(Number::Session, 0).unwrap();
        assert_eq!((main_s.length, sub_s.as_ref().map(|w| w.length)), (5 * 3600, Some(7 * DAY)));
        let (main_f, sub_f) = p.pair(Number::Fullest, 0).unwrap();
        assert_eq!((main_f.length, sub_f.as_ref().map(|w| w.length)), (5 * 3600, Some(7 * DAY)));

        let single = Plan {
            id: "solo".into(),
            name: "Solo".into(),
            maker: "Solo".into(),
            windows: vec![win(40.0, 5000, 7 * DAY)],
            seen: 0,
            spare: 0,
        };
        assert_eq!(single.pair(Number::Week, 0).unwrap().1, None);
    }
    #[test]
    fn codex_rpc_and_bridge_dedup() {
        let rpc = r#"{"id":2,"result":{"rateLimitsByLimitId":{"codex":{"primary":{"usedPercent":100,"windowDurationMins":300,"resetsAt":20000},"secondary":{"usedPercent":18,"windowDurationMins":10080,"resetsAt":900000}}}}}"#;
        let p = codex_rpc(rpc, 1000).unwrap();
        assert_eq!((p.id.as_str(), p.maker.as_str()), ("codex", "Codex"));
        assert_eq!(p.windows.len(), 2);
        assert_eq!((p.windows[0].label.as_str(), p.windows[0].used), ("5h", 100.0));
        assert_eq!((p.windows[1].label.as_str(), p.windows[1].used), ("7d", 18.0));

        // Expired window is dropped.
        let exp = codex_rpc(rpc, 25000).unwrap();
        assert_eq!(exp.windows.len(), 1);
        assert_eq!(exp.windows[0].label, "7d");

        // Bridge JSON normalizes ID to match built-in codex & agy so merge() keeps only newest.
        let mut bridge_codex = own(r#"{"seen":500,"name":"Codex","windows":[{"label":"5h","used":100,"minutes":300,"of":100,"resets_at":20000}]}"#, "C:/Users/x/SmoothCodex/limits.json", 500).remove(0);
        normalize_provider_id(&mut bridge_codex, "C:/Users/x/SmoothCodex/limits.json");
        let stale_codex = Plan { id: "codex".into(), name: "Codex".into(), maker: "Codex".into(), windows: vec![win(37.0, 20000, 18000)], seen: 200, spare: 0 };
        let merged = merge(vec![stale_codex, bridge_codex]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].windows[0].used, 100.0);

        let mut bridge_agy = own(r#"{"seen":600,"name":"Antigravity","windows":[{"label":"5h","used":22,"minutes":300,"of":100}]}"#, "C:/Users/x/SmoothAntigravity/limits.json", 600).remove(0);
        normalize_provider_id(&mut bridge_agy, "C:/Users/x/SmoothAntigravity/limits.json");
        assert_eq!((bridge_agy.id.as_str(), bridge_agy.name.as_str()), ("agy:Gemini Models", "Gemini"));
    }
    #[test]
    fn newer_codex_reading_wins_over_newer_file_mtime() {
        let line = |at: i64, used: i64| format!(r#"{{"timestamp":{at},"payload":{{"type":"token_count","rate_limits":{{"primary":{{"used_percent":{used},"resets_at":700}}}}}}}}"#);
        let files = [(300, line(100, 37)), (50, line(200, 100))];
        let p = newest_codex(&files, |s| Some(s.clone().into_bytes())).unwrap();
        assert_eq!((p.seen, p.windows[0].used), (200, 100.0));
        // NaN / Infinity rejected.
        assert_eq!(num(&serde_json::json!({"x": "NaN"}), &["x"]), None);
        assert_eq!(num(&serde_json::json!({"x": "inf"}), &["x"]), None);
    }
    #[test]
    fn opencode_message_tokens() {
        let j = r#"{"sessionID":"ses_12345678","modelID":"deepseek-r1-free","time":{"created":1798300000000},"tokens":{"input":1200,"output":450,"cache":{"read":3000,"write":100}}}"#;
        let row = parse_opencode_message(j, "fallback", Some("Refactoring parser"), 0, Date::new(2026, 12, 20)).unwrap();
        assert_eq!(row.service, "OpenCode");
        assert_eq!(row.chat_id, "ses_12345678");
        assert_eq!(row.title, "Refactoring parser");
        assert_eq!(row.model, "deepseek-r1-free");
        assert_eq!((row.input, row.output, row.cached), (1300, 450, 3000));
        assert_eq!(row.active(), 1750);
    }
}
