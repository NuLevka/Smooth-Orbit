//! Public, anonymous release checks.
use crate::jobs::{Link, Msg};
use smooth_core::changelog::is_newer;
use smooth_platform::{util, web};
use std::fs::OpenOptions;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW};

const MAX_ZIP_BYTES: usize = 256 << 20;
const MAX_SUMS_BYTES: usize = 1 << 20;
const MAX_API_BYTES: usize = 2 << 20;
const INSTALLER_TIMEOUT: Duration = Duration::from_secs(240);
const INSTALLER_POLL: Duration = Duration::from_millis(250);
const STAGE_PREFIX: &str = "SmoothOrbit-";
const STALE_STAGE_AGE: Duration = Duration::from_secs(3600);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub title: String,
    pub notes: String,
    pub html_url: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub sums_url: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading(ReleaseInfo, u8),
    Installing(String),
    Error(String),
}

pub(crate) fn api_get_json(url: &str) -> Result<serde_json::Value, (Option<u32>, String)> {
    let headers = [
        ("Accept", "application/vnd.github+json"),
        ("X-GitHub-Api-Version", "2022-11-28"),
    ];
    match web::fetch_headers(url, &headers, true, MAX_API_BYTES, |_| {}) {
        Ok((_, _, body)) => serde_json::from_slice(&body)
            .map_err(|e| (None, format!("JSON: {e}"))),
        Err(e) => {
            let raw = e.code().0 as u32;
            let http = if (raw & 0xFFFF_0000) == 0x8019_0000 { Some(raw & 0xFFFF) } else { None };
            Err((http, e.message()))
        }
    }
}

const TRUSTED_GITHUB_HOSTS: &[&str] = &[
    "github.com",
    "api.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

pub(crate) fn is_trusted_github_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains(':') {
        return false;
    }
    let host = authority.to_ascii_lowercase();
    TRUSTED_GITHUB_HOSTS.iter().any(|allowed| host == *allowed)
}

pub(crate) fn download_asset_bytes(
    asset_url: &str,
    limit: usize,
    mut so_far: impl FnMut(usize),
) -> Result<Vec<u8>, String> {
    if !is_trusted_github_url(asset_url) {
        return Err("Untrusted download URL".into());
    }
    let headers = [
        ("Accept", "application/octet-stream"),
        ("X-GitHub-Api-Version", "2022-11-28"),
    ];
    let (code, loc, body) = web::fetch_headers(asset_url, &headers, false, limit, &mut so_far)
        .map_err(|e| e.message())?;
    if code == 200 {
        return Ok(body);
    }
    if let Some(target) = loc {
        if !is_trusted_github_url(&target) {
            return Err("Untrusted redirect URL".into());
        }
        // Never forward custom headers to signed storage redirects.
        return web::fetch(&target, limit, so_far).map_err(|e| e.message());
    }
    Err(format!("HTTP {code} (no redirect location)"))
}

pub fn check(repo: &str, asset_name: &str) -> UpdateState {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let json = match api_get_json(&url) {
        Ok(v) => v,
        Err((_, msg)) => return UpdateState::Error(msg),
    };

    if json.get("draft").and_then(|v| v.as_bool()) == Some(true)
        || json.get("prerelease").and_then(|v| v.as_bool()) == Some(true)
    {
        return UpdateState::UpToDate;
    }

    let tag = json.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if tag.is_empty() {
        return UpdateState::Error("Missing tag_name".into());
    }
    if !is_newer(&tag, smooth_core::VERSION) {
        return UpdateState::UpToDate;
    }

    let assets = json.get("assets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let Some(zip_asset) = assets.iter().find(|a| a.get("name").and_then(|n| n.as_str()) == Some(asset_name)) else {
        return UpdateState::Error(format!("Asset {asset_name} not found in {tag}"));
    };
    let Some(asset_url) = zip_asset
        .get("browser_download_url")
        .or_else(|| zip_asset.get("url"))
        .and_then(|u| u.as_str())
        .map(str::to_string)
    else {
        return UpdateState::Error("Missing asset URL".into());
    };
    if !is_trusted_github_url(&asset_url) {
        return UpdateState::Error("Untrusted asset URL".into());
    }
    let asset_size = zip_asset.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
    let sums_url = assets
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("SHA256SUMS.txt"))
        .and_then(|a| {
            a.get("browser_download_url")
                .or_else(|| a.get("url"))
                .and_then(|u| u.as_str())
                .map(str::to_string)
        })
        .filter(|u| is_trusted_github_url(u));

    let fallback_html = format!("https://github.com/{repo}/releases");
    let html_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|u| is_trusted_github_url(u))
        .unwrap_or(&fallback_html)
        .to_string();

    let info = ReleaseInfo {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        title: json.get("name").and_then(|v| v.as_str()).unwrap_or(&tag).to_string(),
        notes: json.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        html_url,
        tag,
        asset_url,
        asset_size,
        sums_url,
    };
    UpdateState::Available(info)
}

pub(crate) fn fetch_release_assets(repo: &str, tag_hint: &str) -> Result<(String, Vec<serde_json::Value>), String> {
    let tag_url = format!("https://api.github.com/repos/{repo}/releases/tags/{tag_hint}");
    let json = match api_get_json(&tag_url) {
        Ok(v) => v,
        Err(_) => {
            let latest_url = format!("https://api.github.com/repos/{repo}/releases/latest");
            api_get_json(&latest_url).map_err(|(_, msg)| msg)?
        }
    };
    if json.get("draft").and_then(|v| v.as_bool()) == Some(true)
        || json.get("prerelease").and_then(|v| v.as_bool()) == Some(true)
    {
        return Err("No published release found".into());
    }
    let tag = json.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let assets = json.get("assets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if tag.is_empty() || assets.is_empty() {
        return Err("Release has no assets".into());
    }
    Ok((tag, assets))
}

pub(crate) fn parse_sha256_for_asset(sums_text: &str, filename: &str) -> Option<String> {
    parse_expected_sha(sums_text, filename)
}

pub(crate) fn extract_zip_safe(zip_path: &Path, extract_dir: &Path) -> Result<(), String> {
    let ps = powershell_exe();
    let zp = zip_path.display().to_string().replace('\'', "''");
    let ed = extract_dir.display().to_string().replace('\'', "''");
    let expand_cmd = format!(
        "$ErrorActionPreference='Stop';Add-Type -AssemblyName System.IO.Compression.FileSystem;$base=[IO.Path]::GetFullPath('{ed}')+'\\';[void][IO.Directory]::CreateDirectory($base);$z=[IO.Compression.ZipFile]::OpenRead('{zp}');try{{foreach($e in $z.Entries){{if([string]::IsNullOrEmpty($e.Name)){{continue}};$dest=[IO.Path]::GetFullPath([IO.Path]::Combine($base,$e.FullName));if(!$dest.StartsWith($base,[StringComparison]::OrdinalIgnoreCase)){{throw 'Invalid archive path'}};[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dest));$in=$e.Open();try{{$out=[IO.File]::Create($dest);try{{$in.CopyTo($out)}}finally{{$out.Dispose()}}}}finally{{$in.Dispose()}}}}}}finally{{$z.Dispose()}}"
    );
    match Command::new(&ps)
        .args(["-NoProfile", "-Command", &expand_cmd])
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .output()
    {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            let err_txt = String::from_utf8_lossy(&out.stderr);
            Err(match first_meaningful_line(&err_txt) {
                Some(line) => format!("Archive unpack failed: {line}"),
                None => "Archive unpack failed".into(),
            })
        }
        Err(e) => Err(format!("Archive unpack failed: {e}")),
    }
}

fn parse_expected_sha(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?;
        if hash.len() == 64 && name.eq_ignore_ascii_case(filename) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub(crate) fn sha256_hex(data: &[u8]) -> Result<String, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Security::Cryptography::{
        BCryptCloseAlgorithmProvider, BCryptHash, BCryptOpenAlgorithmProvider,
        BCRYPT_ALG_HANDLE, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS, BCRYPT_SHA256_ALGORITHM,
    };

    struct AlgGuard(BCRYPT_ALG_HANDLE);
    impl Drop for AlgGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = BCryptCloseAlgorithmProvider(self.0, 0);
            }
        }
    }

    let mut alg = BCRYPT_ALG_HANDLE::default();
    let status = unsafe {
        BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            PCWSTR::null(),
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        )
    };
    if status.is_err() {
        return Err(format!("BCrypt open failed: 0x{:08x}", status.0 as u32));
    }
    let _guard = AlgGuard(alg);

    let mut digest = [0u8; 32];
    let status = unsafe { BCryptHash(alg, None, data, &mut digest) };
    if status.is_err() {
        return Err(format!("BCrypt hash failed: 0x{:08x}", status.0 as u32));
    }

    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

fn verify_sha256_bytes(data: &[u8], expected: &str) -> Result<(), String> {
    let actual = sha256_hex(data)?;
    if actual != expected.to_ascii_lowercase() {
        return Err("SHA-256 mismatch".into());
    }
    Ok(())
}

fn find_install_ps1(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("Install.ps1");
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let sub = entry.path().join("Install.ps1");
        if sub.is_file() {
            return Some(sub);
        }
    }
    None
}

fn powershell_exe() -> PathBuf {
    if let Some(root) = std::env::var_os("SystemRoot") {
        let full = PathBuf::from(root)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        if full.is_file() {
            return full;
        }
    }
    PathBuf::from("powershell.exe")
}

fn installer_creation_flags() -> u32 {
    // CREATE_NO_WINDOW and DETACHED_PROCESS are mutually exclusive in CreateProcessW.
    // CREATE_NO_WINDOW keeps a hidden console host so PowerShell runs reliably without flashing a window,
    // while CREATE_NEW_PROCESS_GROUP isolates it from parent console signals.
    CREATE_NO_WINDOW.0 | CREATE_NEW_PROCESS_GROUP.0
}

fn cleanup_stale_stages(temp_root: &Path, max_age: Duration) {
    let Ok(entries) = std::fs::read_dir(temp_root) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with(STAGE_PREFIX) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let old = max_age.is_zero()
            || meta
                .modified()
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .is_some_and(|age| age >= max_age);
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn is_ps_boilerplate(line: &str) -> bool {
    let l = line.trim();
    if l.is_empty() {
        return true;
    }
    l.starts_with("At ")
        || l.starts_with("в ")
        || l.starts_with("+ ")
        || l == "+"
        || l.starts_with("CategoryInfo")
        || l.starts_with("FullyQualifiedErrorId")
        || l.chars().all(|c| matches!(c, '~' | '+' | '-' | ' ' | '\t'))
}

fn first_meaningful_line(log: &str) -> Option<String> {
    let clean = log.trim_start_matches('\u{feff}');
    for raw in clean.lines() {
        let trimmed = raw.trim();
        if is_ps_boilerplate(trimmed) {
            continue;
        }
        let mut s: String = trimmed.chars().take(180).collect();
        if trimmed.chars().count() > 180 {
            s.push('…');
        }
        return Some(s);
    }
    None
}

fn summarize_installer_failure(code: Option<i32>, log: &str) -> String {
    let detail = first_meaningful_line(log);
    match (code, detail) {
        (Some(0), None) => "Installer exited without restarting Orbit (see update.log)".into(),
        (Some(c), Some(msg)) if c != 0 => format!("Installer failed (exit {c}): {msg}"),
        (_, Some(msg)) => format!("Installer failed: {msg}"),
        (Some(c), None) => format!("Installer failed (exit {c}) — see update.log"),
        (None, None) => "Installer failed — see update.log".into(),
    }
}

fn spawn_installer(install_ps1: &Path, work_dir: &Path, log_path: &Path) -> std::io::Result<std::process::Child> {
    let (stdout_io, stderr_io) = match OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(log_path)
    {
        Ok(out_file) => match out_file.try_clone() {
            Ok(err_file) => (Stdio::from(out_file), Stdio::from(err_file)),
            Err(_) => (Stdio::from(out_file), Stdio::null()),
        },
        Err(_) => (Stdio::null(), Stdio::null()),
    };

    Command::new(powershell_exe())
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &install_ps1.to_string_lossy(),
            "-Update",
        ])
        .current_dir(work_dir)
        .creation_flags(installer_creation_flags())
        .stdin(Stdio::null())
        .stdout(stdout_io)
        .stderr(stderr_io)
        .spawn()
}

fn wait_installer(child: &mut std::process::Child, timeout: Duration) -> std::io::Result<Option<std::process::ExitStatus>> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? { return Ok(Some(status)); }
        if started.elapsed() >= timeout { return Ok(None); }
        std::thread::sleep(INSTALLER_POLL);
    }
}

pub fn download_and_install(info: ReleaseInfo, link: Link) {
    cleanup_stale_stages(&std::env::temp_dir(), STALE_STAGE_AGE);

    let expected_sha = info.sums_url.as_deref().and_then(|u| {
        download_asset_bytes(u, MAX_SUMS_BYTES, |_| {}).ok().and_then(|b| {
            let txt = String::from_utf8_lossy(&b);
            parse_expected_sha(&txt, smooth_core::update_asset())
        })
    });

    let total = info.asset_size.max(1);
    let mut last_pct: u8 = 0;
    if expected_sha.is_none() {
        link.send(Msg::UpdateState(UpdateState::Error("Missing SHA-256".into())));
        return;
    }
    let bytes = match download_asset_bytes(&info.asset_url, MAX_ZIP_BYTES, |got| {
        let pct = ((got as u64).saturating_mul(100) / total).min(99) as u8;
        if pct >= last_pct.saturating_add(4) {
            last_pct = pct;
            link.send(Msg::UpdateProgress(pct));
        }
    }) {
        Ok(b) => b,
        Err(e) => {
            link.send(Msg::UpdateState(UpdateState::Error(e)));
            return;
        }
    };

    if let Some(exp) = expected_sha {
        if let Err(e) = verify_sha256_bytes(&bytes, &exp) {
            link.send(Msg::UpdateState(UpdateState::Error(e)));
            return;
        }
    }

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let stage = std::env::temp_dir().join(format!("{STAGE_PREFIX}{}-{stamp}", std::process::id()));
    if let Err(e) = std::fs::create_dir(&stage) {
        link.send(Msg::UpdateState(UpdateState::Error(e.to_string())));
        return;
    }
    let zip_path = stage.join(smooth_core::update_asset());
    if let Err(e) = std::fs::write(&zip_path, &bytes) {
        let _ = std::fs::remove_dir_all(&stage);
        link.send(Msg::UpdateState(UpdateState::Error(e.to_string())));
        return;
    }

    let extract_dir = stage.join("unpacked");
    if let Err(msg) = extract_zip_safe(&zip_path, &extract_dir) {
        let _ = std::fs::remove_dir_all(&stage);
        link.send(Msg::UpdateState(UpdateState::Error(msg)));
        return;
    }

    let Some(install_ps1) = find_install_ps1(&extract_dir) else {
        let _ = std::fs::remove_dir_all(&stage);
        link.send(Msg::UpdateState(UpdateState::Error("Install.ps1 not found in archive".into())));
        return;
    };

    link.send(Msg::UpdateState(UpdateState::Installing(info.tag.clone())));

    let work_dir = install_ps1.parent().unwrap_or(&extract_dir);
    let data_dir = util::data_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    let log_path = data_dir.join("update.log");
    let mut child = match spawn_installer(&install_ps1, work_dir, &log_path) {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&stage);
            link.send(Msg::UpdateState(UpdateState::Error(format!("Installer launch failed: {e}"))));
            return;
        }
    };

    match wait_installer(&mut child, INSTALLER_TIMEOUT) {
        Ok(Some(status)) => {
            // A successful restart normally exits Orbit before this point.
            std::thread::sleep(Duration::from_millis(500));
            let bytes = std::fs::read(&log_path).unwrap_or_default();
            let msg = summarize_installer_failure(status.code(), &String::from_utf8_lossy(&bytes));
            let _ = std::fs::remove_dir_all(&stage);
            link.send(Msg::UpdateState(UpdateState::Error(msg)));
        }
        Ok(None) => {
            let bytes = std::fs::read(&log_path).unwrap_or_default();
            let msg = match first_meaningful_line(&String::from_utf8_lossy(&bytes)) {
                Some(line) => format!("Installer timed out: {line}"),
                None => "Installer timed out — see update.log".into(),
            };
            link.send(Msg::UpdateState(UpdateState::Error(msg)));
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&stage);
            link.send(Msg::UpdateState(UpdateState::Error(format!("Installer monitor error: {e}"))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_powershell_installer() {
        let dir = std::env::temp_dir().join(format!("Orbit test {} {}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();
        let script = dir.join("Install.ps1");
        let log = dir.join("update.log");
        for (body, expected) in [("exit 0", 0), ("exit 7", 7)] {
            std::fs::write(&script, format!("param([switch]$Update)\nif (!$Update) {{ exit 8 }}\nWrite-Output orbit-test\n{body}")).unwrap();
            let mut child = spawn_installer(&script, &dir, &log).unwrap();
            assert_eq!(wait_installer(&mut child, Duration::from_secs(30)).unwrap().unwrap().code(), Some(expected));
            assert!(std::fs::read_to_string(&log).unwrap().contains("orbit-test"));
        }
        std::fs::write(&script, "param([switch]$Update)\nStart-Sleep -Seconds 30").unwrap();
        let mut child = spawn_installer(&script, &dir, &log).unwrap();
        let result = wait_installer(&mut child, Duration::from_millis(500));
        let _ = child.kill();
        child.wait().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn trusted_github_urls() {
        assert!(is_trusted_github_url("https://github.com/NuLevka/Smooth-Orbit/releases/download/v1.0.0/Smooth-Orbit-Standard.zip"));
        assert!(is_trusted_github_url("https://api.github.com/repos/NuLevka/Smooth-Orbit/releases/latest"));
        assert!(is_trusted_github_url("https://objects.githubusercontent.com/github-production-release-asset-2e65be/test"));
        assert!(is_trusted_github_url("https://release-assets.githubusercontent.com/github-production-release-asset/test"));
        assert!(!is_trusted_github_url("http://github.com/NuLevka/Smooth-Orbit/releases"));
        assert!(!is_trusted_github_url("https://evil.com/Smooth-Orbit-Standard.zip"));
        assert!(!is_trusted_github_url("https://github.com.evil.com/Smooth-Orbit-Standard.zip"));
        assert!(!is_trusted_github_url("https://user@github.com/NuLevka/Smooth-Orbit"));
        assert!(!is_trusted_github_url("https://github.com:443/NuLevka/Smooth-Orbit"));
    }

    #[test]
    fn parse_sha256_manifest() {
        let std_hash = "951956cc9059fc0447d127a83fe8a857d8a78255bad1b98fbc5f5ac18a507ea1";
        let enh_hash = "67752e1678a723dbe5a2365a3c81998e72ce534545fe67bd65efe55825b37bf7";
        let txt = format!("{std_hash}  Smooth-Orbit-Standard.zip\n{enh_hash}  Smooth-Orbit-Enhanced.zip\n");
        assert_eq!(parse_expected_sha(&txt, "Smooth-Orbit-Standard.zip").as_deref(), Some(std_hash));
        assert_eq!(parse_expected_sha(&txt, "Smooth-Orbit-Enhanced.zip").as_deref(), Some(enh_hash));
        assert_eq!(parse_expected_sha("deadbeef  Smooth-Orbit-Standard.zip\n", "Smooth-Orbit-Standard.zip"), None);
        assert_eq!(parse_expected_sha("malformed_line\n", "Smooth-Orbit-Standard.zip"), None);
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b"").unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn creation_flags_exclude_detached_process() {
        use windows::Win32::System::Threading::DETACHED_PROCESS;
        let flags = installer_creation_flags();
        assert_ne!(flags & CREATE_NO_WINDOW.0, 0);
        assert_ne!(flags & CREATE_NEW_PROCESS_GROUP.0, 0);
        assert_eq!(flags & DETACHED_PROCESS.0, 0);
    }

    #[test]
    fn installer_error_summary_extracts_message() {
        let ps_err = "\r\nAt C:\\Temp\\Install.ps1:159 char:16\r\n+     throw 'Access denied'\r\n+     ~~~~~~~~~~~~~~~~~~~~~\r\nAccess to the path is denied.\r\n    + CategoryInfo : PermissionDenied\r\n";
        assert_eq!(
            summarize_installer_failure(Some(1), ps_err),
            "Installer failed (exit 1): Access to the path is denied."
        );
        assert_eq!(
            summarize_installer_failure(Some(0), ""),
            "Installer exited without restarting Orbit (see update.log)"
        );
        assert_eq!(
            summarize_installer_failure(Some(1), ""),
            "Installer failed (exit 1) — see update.log"
        );
        let cyrillic = "Ошибка ".repeat(40);
        let summary = summarize_installer_failure(Some(1), &cyrillic);
        assert!(summary.starts_with("Installer failed (exit 1): Ошибка "));
        assert!(summary.ends_with('…'));
    }

    #[test]
    fn stale_stage_cleanup_only_removes_old_orbit_dirs() {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let root = std::env::temp_dir().join(format!("smooth-updater-test-{}-{stamp}", std::process::id()));
        let orbit_dir = root.join("SmoothOrbit-999-1");
        let other_dir = root.join("OtherApp-1");
        std::fs::create_dir_all(&orbit_dir).unwrap();
        std::fs::create_dir_all(&other_dir).unwrap();
        cleanup_stale_stages(&root, Duration::from_secs(3600));
        assert!(orbit_dir.is_dir());
        assert!(other_dir.is_dir());
        cleanup_stale_stages(&root, Duration::ZERO);
        assert!(!orbit_dir.exists());
        assert!(other_dir.is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }
}
