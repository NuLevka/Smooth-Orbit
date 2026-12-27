//! Reads 7-day per-chat token usage from local Codex, Antigravity and Claude Code session logs.
//! Uses `smooth_platform::sqlite::Db` (Windows' built-in `winsqlite3.dll`, read-only) to enrich chat titles.
use smooth_core::date::{Date, DAY};
use smooth_core::usage::{self, ChatDay, History};
use smooth_platform as os;
use smooth_platform::sqlite::Db;
use std::collections::HashMap;
use std::ffi::CStr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

fn read_titles(db_path: &Path, sql: &CStr) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(db) = Db::open(db_path) else { return out };
    let Some(rows) = db.rows(sql, 0) else { return out };
    for r in rows {
        if r.len() < 2 {
            continue;
        }
        let clean = usage::clean_title(&r[1], 56);
        if !r[0].is_empty() && !clean.is_empty() {
            out.insert(r[0].clone(), clean);
        }
    }
    out
}

fn file_stamp(path: &Path) -> Option<(u64, i64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    Some((meta.len(), mtime))
}

fn walk_jsonl(dir: &Path, cutoff: i64, out: &mut Vec<(PathBuf, u64, i64)>) {
    walk_ext(dir, "jsonl", cutoff, out);
}

fn walk_ext(dir: &Path, ext: &str, cutoff: i64, out: &mut Vec<(PathBuf, u64, i64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            walk_ext(&p, ext, cutoff, out);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
            if let Some((len, mtime)) = file_stamp(&p) {
                if mtime >= cutoff {
                    out.push((p, len, mtime));
                }
            }
        }
    }
}

/// Extract UUID-like session id from Codex rollout filename.
fn codex_id(path: &Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if stem.len() >= 36 {
        let tail = &stem[stem.len() - 36..];
        if tail.chars().filter(|c| *c == '-').count() == 4 {
            return tail.to_string();
        }
    }
    stem.to_string()
}

struct Cached {
    len: u64,
    mtime: i64,
    min_day: Date,
    tz_offset: i64,
    rows: Vec<ChatDay>,
}

static CACHE: Mutex<Option<HashMap<PathBuf, Cached>>> = Mutex::new(None);

fn parse_cached<F>(path: &Path, len: u64, mtime: i64, min_day: Date, tz_offset: i64, parse: F) -> Vec<ChatDay>
where
    F: FnOnce(&str) -> Vec<ChatDay>,
{
    if let Ok(guard) = CACHE.lock() {
        if let Some(c) = guard.as_ref().and_then(|m| m.get(path)) {
            if c.len == len && c.mtime == mtime && c.min_day == min_day && c.tz_offset == tz_offset {
                return c.rows.clone();
            }
        }
    }
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    let rows = parse(&text);
    if let Ok(mut guard) = CACHE.lock() {
        guard.get_or_insert_with(HashMap::new).insert(path.to_path_buf(), Cached { len, mtime, min_day, tz_offset, rows: rows.clone() });
    }
    rows
}

fn merge_rows(rows: Vec<ChatDay>, min_day: Date, today: Date) -> Vec<ChatDay> {
    let mut map: HashMap<(i64, String, String), ChatDay> = HashMap::new();
    for r in rows {
        if r.day < min_day || r.day > today || (r.active() == 0 && r.cached == 0) {
            continue;
        }
        let key = (r.day.days(), r.service.clone(), r.chat_id.clone());
        match map.get_mut(&key) {
            Some(e) => {
                e.input = e.input.saturating_add(r.input);
                e.output = e.output.saturating_add(r.output);
                e.cached = e.cached.saturating_add(r.cached);
                if e.model.is_empty() && !r.model.is_empty() {
                    e.model = r.model;
                }
                if e.title.len() < r.title.len() {
                    e.title = r.title;
                }
            }
            None => {
                map.insert(key, r);
            }
        }
    }
    let mut out: Vec<ChatDay> = map.into_values().collect();
    out.sort_by(|a, b| b.day.cmp(&a.day).then_with(|| b.active().cmp(&a.active())));
    out
}

pub fn collect() -> History {
    let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
        return History::default();
    };
    let now_utc = os::util::now();
    let tz_offset = os::util::local_now() - now_utc;
    let today = Date::of(now_utc + tz_offset);
    let min_day = today.add(-6);
    let cutoff = now_utc - 8 * DAY;

    let mut all_rows: Vec<ChatDay> = vec![];
    let mut seen_paths: Vec<PathBuf> = vec![];

    // 1. Codex sessions + SQLite titles
    let codex_root = home.join(".codex");
    if codex_root.is_dir() {
        let titles = read_titles(
            &codex_root.join("state_5.sqlite"),
            c"SELECT id, COALESCE(NULLIF(trim(name),''), NULLIF(trim(title),''), trim(first_user_message)) FROM threads",
        );
        let mut files = vec![];
        walk_jsonl(&codex_root.join("sessions"), cutoff, &mut files);
        walk_jsonl(&codex_root.join("archived_sessions"), cutoff, &mut files);
        for (p, len, mtime) in files {
            let id = codex_id(&p);
            let title_hint = titles.get(&id).map(String::as_str);
            seen_paths.push(p.clone());
            let mut rows = parse_cached(&p, len, mtime, min_day, tz_offset, |text| {
                usage::parse_codex_session(text, &id, title_hint, tz_offset, min_day)
            });
            if let Some(t) = title_hint {
                for r in &mut rows {
                    r.title = t.to_string();
                }
            }
            all_rows.extend(rows);
        }
    }

    // 2. Antigravity brain transcripts + SQLite titles
    let ag_root = home.join(".gemini").join("antigravity");
    if ag_root.is_dir() {
        let titles = read_titles(
            &ag_root.join("conversation_summaries.db"),
            c"SELECT conversation_id, title FROM conversation_summaries",
        );
        if let Ok(entries) = std::fs::read_dir(ag_root.join("brain")) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if !dir.is_dir() {
                    continue;
                }
                let log = dir.join(".system_generated").join("logs").join("transcript.jsonl");
                let Some((len, mtime)) = file_stamp(&log) else { continue };
                if mtime < cutoff {
                    continue;
                }
                let id = entry.file_name().to_string_lossy().into_owned();
                let title_hint = titles.get(&id).map(String::as_str);
                seen_paths.push(log.clone());
                let mut rows = parse_cached(&log, len, mtime, min_day, tz_offset, |text| {
                    usage::parse_antigravity_transcript(text, &id, title_hint, tz_offset, min_day)
                });
                if let Some(t) = title_hint {
                    for r in &mut rows {
                        r.title = t.to_string();
                    }
                }
                all_rows.extend(rows);
            }
        }
    }

    // 3. Claude Code projects/**/*.jsonl
    let claude_root = home.join(".claude").join("projects");
    if claude_root.is_dir() {
        let mut files = vec![];
        walk_jsonl(&claude_root, cutoff, &mut files);
        for (p, len, mtime) in files {
            let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or("claude").to_string();
            seen_paths.push(p.clone());
            let rows = parse_cached(&p, len, mtime, min_day, tz_offset, |text| {
                usage::parse_claude_session(text, &id, tz_offset, min_day)
            });
            all_rows.extend(rows);
        }
    }

    // 4. OpenCode (v1 JSON files under storage/message/**/*.json or v1 SQLite `message`/`session` tables)
    let oc_root = home.join(".local").join("share").join("opencode");
    if oc_root.is_dir() {
        let oc_titles = read_titles(&oc_root.join("opencode.db"), c"SELECT id, title FROM session");
        let msg_dir = oc_root.join("storage").join("message");
        if msg_dir.is_dir() {
            let mut oc_files = vec![];
            walk_ext(&msg_dir, "json", cutoff, &mut oc_files);
            for (p, len, mtime) in oc_files {
                let fallback_id = p.file_stem().and_then(|s| s.to_str()).unwrap_or("opencode").to_string();
                let parent_id = p.parent().and_then(|d| d.file_name()).and_then(|s| s.to_str()).unwrap_or(&fallback_id);
                let title_hint = oc_titles.get(parent_id).map(String::as_str);
                seen_paths.push(p.clone());
                let rows = parse_cached(&p, len, mtime, min_day, tz_offset, |text| {
                    usage::parse_opencode_message(text, parent_id, title_hint, tz_offset, min_day).into_iter().collect()
                });
                all_rows.extend(rows);
            }
        }
        let oc_db = oc_root.join("opencode.db");
        if let Some(db) = Db::open(&oc_db) {
            if let Some(rows) = db.rows(c"SELECT session_id, data FROM message WHERE data LIKE '%tokens%'", 0) {
                for r in rows {
                    if r.len() < 2 {
                        continue;
                    }
                    let title_hint = oc_titles.get(&r[0]).map(String::as_str);
                    if let Some(row) = usage::parse_opencode_message(&r[1], &r[0], title_hint, tz_offset, min_day) {
                        all_rows.push(row);
                    }
                }
            }
        }
    }

    if let Ok(mut guard) = CACHE.lock() {
        if let Some(map) = guard.as_mut() {
            map.retain(|k, _| seen_paths.contains(k));
        }
    }

    History { rows: merge_rows(all_rows, min_day, today) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_sqlite_returns_empty() {
        let m = read_titles(Path::new(r"C:\nonexistent\smooth_missing.db"), c"SELECT 1, 'x'");
        assert!(m.is_empty());
    }

    #[test]
    fn collect_does_not_panic() {
        let h = collect();
        let today = Date::of(os::util::local_now());
        let svcs = h.services(today);
        let (wa, wc) = h.week_totals(today, "");
        eprintln!(
            "ai_history summary: rows={} services={:?} week_active={} week_cache={}",
            h.rows.len(),
            svcs,
            usage::fmt_tokens(wa),
            usage::fmt_tokens(wc)
        );
    }
}
