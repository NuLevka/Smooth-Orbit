//! On-demand downloadable and removable feature packs for Smooth Orbit.
use crate::jobs::{Link, Msg};
use crate::state::Page;
use crate::updater::{
    download_asset_bytes, extract_zip_safe, fetch_release_assets, is_trusted_github_url,
    parse_sha256_for_asset, sha256_hex,
};
use smooth_platform::util;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject, CREATE_NO_WINDOW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};

const MAX_PACK_BYTES: usize = 200 << 20;
const MAX_SUMS_BYTES: usize = 1 << 20;
const SYNC_DIR_NAME: &str = "syncthing-windows-amd64-v2.2.0";
const EVERYTHING_DIR_NAME: &str = "Everything-1.4.1.1032";

/// Resolve the standalone Battery helper (`Silky/Battery/OrbitBattery.exe`), falling back to legacy `Silky/Silky.exe`.
pub fn battery_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dedicated = exe.with_file_name("Silky").join("Battery").join("OrbitBattery.exe");
    if dedicated.is_file() {
        return Some(dedicated);
    }
    let legacy = exe.with_file_name("Silky").join("Silky.exe");
    legacy.is_file().then_some(legacy)
}

/// Resolve the standalone Converter/PDF preview helper (`Silky/Convert/OrbitConvert.exe`), falling back to legacy `Silky/Silky.exe`.
pub fn convert_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dedicated = exe.with_file_name("Silky").join("Convert").join("OrbitConvert.exe");
    if dedicated.is_file() {
        return Some(dedicated);
    }
    let legacy = exe.with_file_name("Silky").join("Silky.exe");
    legacy.is_file().then_some(legacy)
}

/// Resolve the Core lightweight helper (`OrbitTools.exe`) for built-in preview/paste fallback.
pub fn tools_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.with_file_name("OrbitTools.exe");
    exe.is_file().then_some(exe)
}

/// Resolve the optional File manager module executable (`Files/current/OrbitFiles.exe` or legacy names).
pub fn files_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidates = [
        exe.with_file_name("Files").join("current").join("OrbitFiles.exe"),
        exe.with_file_name("Files").join("current").join("rustyfiles.exe"),
        exe.with_file_name("Files").join("OrbitFiles.exe"),
        exe.with_file_name("Files").join("rustyfiles.exe"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

/// Resolve an admin-protected Orbit Task Manager installed under `%ProgramFiles%\Smooth Orbit\TaskManager\`.
pub fn taskmgr_protected_exe() -> Option<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    let is_reparse = |p: &Path| {
        std::fs::symlink_metadata(p)
            .map(|m| (m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0)
            .unwrap_or(true)
    };
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let root = pf.join("Smooth Orbit");
    let tm_dir = root.join("TaskManager");
    let exe = tm_dir.join("OrbitTaskManager.exe");
    if is_reparse(&root) || is_reparse(&tm_dir) || is_reparse(&exe) {
        return None;
    }
    exe.is_file().then_some(exe)
}

/// Return `true` when Orbit Task Manager is integrated into Windows (`Program Files`,
/// elevated logon preload, and `HKLM\...\IFEO\taskmgr.exe\Debugger` pointing to `OrbitTaskMgrLauncher.exe`).
pub fn taskmgr_system_integrated() -> bool {
    let Some(exe) = taskmgr_protected_exe() else { return false };
    let launcher = exe.with_file_name("OrbitTaskMgrLauncher.exe");
    if !launcher.is_file() {
        return false;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            pdw_type: *mut u32,
            pv_data: *mut u16,
            pcb_data: *mut u32,
        ) -> i32;
    }
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    let sub: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe\0"
        .encode_utf16()
        .collect();
    let val: Vec<u16> = "Debugger\0".encode_utf16().collect();
    let mut buf = [0u16; 512];
    let mut bytes = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            &mut bytes,
        )
    };
    if rc != 0 || bytes < 2 {
        return false;
    }
    let len = (bytes as usize / 2).saturating_sub(1).min(buf.len());
    String::from_utf16_lossy(&buf[..len])
        .to_ascii_lowercase()
        .contains("orbittaskmgrlauncher.exe")
}

pub fn set_taskmgr_system(enabled: bool) -> Result<(), String> {
    let tools = tools_exe().ok_or("Missing OrbitTools.exe")?;
    let status = Command::new(tools)
        .arg(if enabled { "taskmgr-system-on" } else { "taskmgr-system-off" })
        .creation_flags(CREATE_NO_WINDOW.0)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("Failed to update Task Manager system integration".into());
    }
    Ok(())
}

/// Resolve the optional Task Manager module executable (preferring the admin-protected installation).
pub fn taskmgr_exe() -> Option<PathBuf> {
    if let Some(protected) = taskmgr_protected_exe() {
        return Some(protected);
    }
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.with_file_name("TaskManager").join("OrbitTaskManager.exe");
    candidate.is_file().then_some(candidate)
}

/// Return `true` when an `OrbitTaskManager.exe` process is currently running with an elevated token.
pub fn is_taskmgr_running_elevated() -> bool {
    use std::mem::size_of;
    #[repr(C)]
    struct TokenElevation {
        token_is_elevated: u32,
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(process: isize, access: u32, token: *mut isize) -> i32;
        fn GetTokenInformation(token: isize, class: u32, info: *mut std::ffi::c_void, len: u32, ret_len: *mut u32) -> i32;
    }
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION_CLASS: u32 = 20;

    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if name.eq_ignore_ascii_case("OrbitTaskManager.exe") {
                    if let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ProcessID) {
                        let mut tok: isize = 0;
                        if OpenProcessToken(proc_h.0 as isize, TOKEN_QUERY, &mut tok) != 0 {
                            let mut elev = TokenElevation { token_is_elevated: 0 };
                            let mut ret = 0u32;
                            if GetTokenInformation(
                                tok,
                                TOKEN_ELEVATION_CLASS,
                                &mut elev as *mut _ as *mut std::ffi::c_void,
                                size_of::<TokenElevation>() as u32,
                                &mut ret,
                            ) != 0
                                && elev.token_is_elevated != 0
                            {
                                found = true;
                            }
                            let _ = CloseHandle(windows::Win32::Foundation::HANDLE(tok as *mut std::ffi::c_void));
                        }
                        let _ = CloseHandle(proc_h);
                        if found {
                            break;
                        }
                    }
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

pub fn set_files_default(enabled: bool) -> Result<(), String> {
    let tools = tools_exe().ok_or("Missing OrbitTools.exe")?;
    let status = Command::new(tools)
        .arg(if enabled { "files-default-on" } else { "files-default-off" })
        .creation_flags(CREATE_NO_WINDOW.0)
        .status().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("Could not change the default folder handler".into());
    }
    Ok(())
}

/// Check whether the isolated protected Orbit Task Manager admin grant is installed **for the current user SID**.
pub fn taskmgr_admin_grant_ready() -> bool {
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let rt = pf
        .join("Orbit Task Manager Privileged")
        .join("runtime")
        .join("dev.smoothorbit.taskmanager");
    if !rt.is_dir() {
        return false;
    }
    if let Some(sid) = current_user_sid() {
        return rt.join(sid).join("argus-admin.exe").is_file();
    }
    false
}

fn current_user_sid() -> Option<String> {
    use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::core::PWSTR;
    #[link(name = "advapi32")]
    extern "system" {
        fn ConvertSidToStringSidW(sid: windows::Win32::Security::PSID, string_sid: *mut PWSTR) -> i32;
    }
    unsafe {
        let mut token = windows::Win32::Foundation::HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return None;
        }
        let mut needed = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        if needed == 0 {
            let _ = CloseHandle(token);
            return None;
        }
        let mut buf = vec![0u8; needed as usize];
        let ok = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), needed, &mut needed).is_ok();
        let _ = CloseHandle(token);
        if !ok {
            return None;
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut sid_str = PWSTR::null();
        if ConvertSidToStringSidW(user.User.Sid, &mut sid_str) == 0 || sid_str.is_null() {
            return None;
        }
        let out = sid_str.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(sid_str.0.cast())));
        out
    }
}

/// Spawn an executable elevated via `ShellExecuteExW("runas")`. Returns `Ok(true)` if started,
/// `Ok(false)` if the user cancelled UAC (`ERROR_CANCELLED`, 1223), or `Err` on other failures.
fn spawn_elevated(exe: &Path, args: &str) -> Result<bool, String> {
    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = exe.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let params: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    let cwd: Vec<u16> = exe.parent().unwrap_or_else(|| Path::new(".")).to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: if args.is_empty() { PCWSTR::null() } else { PCWSTR(params.as_ptr()) },
        lpDirectory: PCWSTR(cwd.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let ok = unsafe { ShellExecuteExW(&mut info) };
    match ok {
        Ok(()) => {
            if !info.hProcess.is_invalid() {
                unsafe { let _ = CloseHandle(info.hProcess); }
            }
            Ok(true)
        }
        Err(e) if (e.code().0 as u32 & 0xFFFF) == ERROR_CANCELLED.0 => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

/// Open a folder using the Orbit File manager module when enabled (or forced), or Windows Explorer otherwise.
pub fn open_folder_mode(path: Option<&Path>, cfg: &smooth_core::config::Config, accent_hex: &str, force_orbit: bool) {
    if force_orbit || cfg.bar.replace_explorer {
        if let Some(exe) = files_exe() {
            let _ = crate::module_sync::sync_files(cfg, accent_hex);
            let mut cmd = Command::new(exe);
            if let Some(p) = path {
                cmd.arg(p);
            }
            if cmd.spawn().is_ok() {
                return;
            }
        }
    }
    if let Some(p) = path {
        util::open(&p.to_string_lossy());
    } else {
        util::run("explorer.exe", "", false);
    }
}

/// Open a folder using the Orbit File manager module when enabled, or Windows Explorer otherwise.
pub fn open_folder(path: Option<&Path>, cfg: &smooth_core::config::Config, accent_hex: &str) {
    open_folder_mode(path, cfg, accent_hex, false);
}

/// Reveal a file inside Orbit File manager when enabled (opening its parent folder), or Explorer `/select`.
pub fn reveal_in_files(path: &str, cfg: &smooth_core::config::Config, accent_hex: &str) {
    if cfg.bar.replace_explorer {
        if let Some(exe) = files_exe() {
            let _ = crate::module_sync::sync_files(cfg, accent_hex);
            let p = Path::new(path);
            let target = if p.is_dir() { p } else { p.parent().unwrap_or(p) };
            if Command::new(exe).arg(target).spawn().is_ok() {
                return;
            }
        }
    }
    util::reveal(path);
}

/// Open `TaskManager\OrbitTaskManager.exe` with `FILE_SHARE_READ` (denying write/delete on the
/// opened file object during `ShellExecuteExW("runas")`), verify that `inst_dir`, `TaskManager`,
/// and `exe` are not reparse points both before and after opening, and confirm the locked handle's
/// resolved NTFS path via `GetFinalPathNameByHandleW` matches `<inst_dir>\TaskManager\orbittaskmanager.exe`.
/// Standard Windows UAC prompting remains fully intact.
fn open_verified_taskmgr_exe(exe: &Path) -> Option<std::fs::File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    const FILE_SHARE_READ: u32 = 0x0000_0001;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetFinalPathNameByHandleW(
            hfile: *mut std::ffi::c_void,
            lpszfilepath: *mut u16,
            cchfilepath: u32,
            dwflags: u32,
        ) -> u32;
    }

    let is_reparse = |p: &Path| -> bool {
        std::fs::symlink_metadata(p)
            .map(|m| (m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0)
            .unwrap_or(true)
    };

    let Ok(inst_dir) = exe_dir() else { return None };
    let pf_root = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files")).join("Smooth Orbit");
    let roots = [(inst_dir.clone(), inst_dir.join("TaskManager")), (pf_root.clone(), pf_root.join("TaskManager"))];
    let Some((base_dir, tm_dir)) = roots.into_iter().find(|(b, tm)| {
        !is_reparse(b) && !is_reparse(tm) && path_is_inside(exe, tm)
    }) else {
        return None;
    };
    if is_reparse(exe) {
        return None;
    }
    let Some(name) = exe.file_name().and_then(|n| n.to_str()) else { return None };
    if !name.eq_ignore_ascii_case("OrbitTaskManager.exe") {
        return None;
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(exe)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return None;
    }
    let mut buf = [0u16; 1024];
    let len = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), buf.as_mut_ptr(), buf.len() as u32, 0) };
    if len == 0 || (len as usize) >= buf.len() {
        return None;
    }
    let resolved_raw = String::from_utf16_lossy(&buf[..len as usize]).replace('/', "\\");
    let resolved = resolved_raw.strip_prefix(r"\\?\").unwrap_or(&resolved_raw).trim_end_matches('\\').to_ascii_lowercase();
    let expected = format!("{}\\orbittaskmanager.exe", norm_win_path(&tm_dir));
    if resolved != expected {
        return None;
    }
    if is_reparse(&base_dir) || is_reparse(&tm_dir) || is_reparse(exe) {
        return None;
    }
    Some(file)
}

/// Open Task Manager using the Orbit Task Manager module when enabled (or forced), or Windows `taskmgr.exe` otherwise.
/// When `cfg.bar.taskmgr_admin` is true:
/// 1) If an elevated `OrbitTaskManager.exe` is already running (e.g. from the admin Scheduled Task) or the isolated grant exists for the current SID, spawns normally to wake it with zero UAC prompt.
/// 2) Otherwise requests standard Windows UAC elevation via `ShellExecuteExW("runas")` only for verified non-reparse `TaskManager\OrbitTaskManager.exe` while holding a read-only share lock, falling back cleanly on cancel.
pub fn open_task_manager_mode(cfg: &smooth_core::config::Config, accent_hex: &str, force_orbit: bool) {
    if force_orbit || cfg.bar.replace_taskmgr {
        if let Some(exe) = taskmgr_exe() {
            let _ = crate::module_sync::sync_taskmgr(cfg, accent_hex);
            let already_elevated = is_taskmgr_running_elevated() || taskmgr_admin_grant_ready();
            if cfg.bar.taskmgr_admin && !already_elevated {
                if let Some(_lock) = open_verified_taskmgr_exe(&exe) {
                    match spawn_elevated(&exe, "") {
                        Ok(true) => return,
                        Ok(false) => {
                            eprintln!("[OrbitTaskManager] UAC cancelled by user; falling back to standard token.");
                        }
                        Err(e) => {
                            eprintln!("[OrbitTaskManager] Elevated launch failed ({e}); falling back to standard token.");
                        }
                    }
                }
            }
            if Command::new(exe).spawn().is_ok() {
                return;
            }
        }
    }
    util::open("taskmgr.exe");
}

/// Open Task Manager using the Orbit Task Manager module when enabled, or Windows `taskmgr.exe` otherwise.
pub fn open_task_manager(cfg: &smooth_core::config::Config, accent_hex: &str) {
    open_task_manager_mode(cfg, accent_hex, false);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModulePack {
    Transfer,
    Search,
    Battery,
    Converter,
    CpuTemp,
    Sync,
    Files,
    TaskManager,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PackState {
    #[default]
    Idle,
    Downloading(u8),
    Installing,
    Removing,
    Error(String),
}

impl ModulePack {
    pub const ALL: [ModulePack; 8] = [
        ModulePack::Transfer,
        ModulePack::Search,
        ModulePack::Battery,
        ModulePack::Converter,
        ModulePack::CpuTemp,
        ModulePack::Sync,
        ModulePack::Files,
        ModulePack::TaskManager,
    ];

    pub fn asset_name(self) -> &'static str {
        match self {
            ModulePack::Transfer => "Orbit-Transfer.zip",
            ModulePack::Search => "Orbit-Search.zip",
            ModulePack::Battery => "Orbit-Battery.zip",
            ModulePack::Converter => "Orbit-Converter.zip",
            ModulePack::CpuTemp => "Orbit-CpuTemp.zip",
            ModulePack::Sync => "Orbit-Sync.zip",
            ModulePack::Files => "Orbit-Files.zip",
            ModulePack::TaskManager => "Orbit-TaskManager.zip",
        }
    }

    pub fn approx_mb(self) -> u32 {
        match self {
            ModulePack::Transfer => 3,
            ModulePack::Search => 2,
            ModulePack::Battery => 52,
            ModulePack::Converter => 100,
            ModulePack::CpuTemp => 39,
            ModulePack::Sync => 14,
            ModulePack::Files => 42,
            ModulePack::TaskManager => 19,
        }
    }

    pub fn disk_mb(self) -> u32 {
        match self {
            ModulePack::Transfer => 8,
            ModulePack::Search => 3,
            ModulePack::Battery => 128,
            ModulePack::Converter => 250,
            ModulePack::CpuTemp => 82,
            ModulePack::Sync => 28,
            ModulePack::Files => 110,
            ModulePack::TaskManager => 45,
        }
    }

    pub fn installed(self) -> bool {
        match self {
            ModulePack::Transfer => smooth_core::module("Silky/send.exe"),
            ModulePack::Search => smooth_core::module("Search/Everything.exe"),
            ModulePack::Battery => smooth_core::module("Silky/Battery/OrbitBattery.exe") || smooth_core::module("Silky/Silky.exe"),
            ModulePack::Converter => smooth_core::module("Silky/Convert/OrbitConvert.exe") || smooth_core::module("Silky/Silky.exe"),
            ModulePack::CpuTemp => smooth_core::module("CPU-Temp.exe"),
            ModulePack::Sync => {
                if smooth_core::edition() == "Source" {
                    true
                } else {
                    smooth_core::module("Syncthing.md")
                        && util::data_dir().join("Tools").join(SYNC_DIR_NAME).join("syncthing.exe").is_file()
                }
            }
            ModulePack::Files => files_exe().is_some(),
            ModulePack::TaskManager => taskmgr_exe().is_some(),
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            ModulePack::Transfer => "File transfer",
            ModulePack::Search => "Accelerated file search",
            ModulePack::Battery => "Device battery",
            ModulePack::Converter => "Converter",
            ModulePack::CpuTemp => "CPU temperature sensor",
            ModulePack::Sync => "Folder sync",
            ModulePack::Files => "File manager",
            ModulePack::TaskManager => "Task Manager",
        }
    }
}

pub fn installed_summary() -> (usize, u32) {
    let mut count = 0usize;
    let mut mb = 5u32; // Base core footprint
    for pack in ModulePack::ALL {
        if pack.installed() {
            count += 1;
            mb += pack.disk_mb();
        }
    }
    (count, mb)
}

fn exe_dir() -> Result<PathBuf, String> {
    std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Missing executable directory".into())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn norm_win_path(path: &Path) -> String {
    let raw = std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .replace('/', "\\");
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    stripped.trim_end_matches('\\').to_ascii_lowercase()
}

pub(crate) fn path_is_inside(candidate: &Path, dir: &Path) -> bool {
    let d = norm_win_path(dir);
    let c = norm_win_path(candidate);
    if d.is_empty() || c.is_empty() {
        return false;
    }
    let prefix = format!("{d}\\");
    c.starts_with(&prefix)
}

pub(crate) fn is_exe_running(exe: &Path) -> bool {
    let target = norm_win_path(exe);
    if target.is_empty() {
        return false;
    }
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        let mut more = Process32FirstW(snap, &mut entry).is_ok();
        while more {
            let pid = entry.th32ProcessID;
            if pid > 4 {
                if let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(proc_h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                        let p = String::from_utf16_lossy(&buf[..len as usize]);
                        if norm_win_path(Path::new(&p)) == target {
                            found = true;
                        }
                    }
                    let _ = CloseHandle(proc_h);
                    if found {
                        break;
                    }
                }
            }
            more = Process32NextW(snap, &mut entry).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

pub(crate) fn stop_processes_in(dir: &Path, names: &[&str]) -> Result<(), String> {
    if !dir.is_dir() || names.is_empty() {
        return Ok(());
    }
    let wanted: Vec<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
    let me = std::process::id();
    // Keep verified open process handles (with terminate + synchronize rights when permitted)
    // so PID reuse between image path verification and TerminateProcess can never kill an unrelated process.
    let mut handles = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Err("Could not enumerate running processes".into());
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snap, &mut entry).is_ok();
        while more {
            let pid = entry.th32ProcessID;
            if pid > 4 && pid != me {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                let stem = exe_name
                    .strip_suffix(".exe")
                    .or_else(|| exe_name.strip_suffix(".EXE"))
                    .unwrap_or(&exe_name)
                    .to_ascii_lowercase();
                if wanted.iter().any(|w| w == &stem) {
                    if let Ok(proc_h) = OpenProcess(
                        PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
                        false,
                        pid,
                    ) {
                        let mut buf = [0u16; 1024];
                        let mut len = buf.len() as u32;
                        if QueryFullProcessImageNameW(proc_h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                            let full = String::from_utf16_lossy(&buf[..len as usize]);
                            if path_is_inside(Path::new(&full), dir) {
                                handles.push(proc_h);
                            } else {
                                let _ = CloseHandle(proc_h);
                            }
                        } else {
                            let _ = CloseHandle(proc_h);
                        }
                    } else if let Ok(query_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                        let mut buf = [0u16; 1024];
                        let mut len = buf.len() as u32;
                        let matched = QueryFullProcessImageNameW(query_h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
                            .is_ok()
                            && path_is_inside(Path::new(&String::from_utf16_lossy(&buf[..len as usize])), dir);
                        let _ = CloseHandle(query_h);
                        if matched {
                            for h in handles {
                                let _ = CloseHandle(h);
                            }
                            let _ = CloseHandle(snap);
                            return Err("Close the running module (may require administrator) and try again".into());
                        }
                    }
                }
            }
            more = Process32NextW(snap, &mut entry).is_ok();
        }
        let _ = CloseHandle(snap);
    }

    let mut failed = false;
    for proc_h in handles {
        unsafe {
            let _ = TerminateProcess(proc_h, 1);
            let wait = WaitForSingleObject(proc_h, 5000);
            let _ = CloseHandle(proc_h);
            if wait != WAIT_OBJECT_0 {
                failed = true;
            }
        }
    }
    if failed {
        return Err("Close the running module and try again".into());
    }
    Ok(())
}

fn remove_dir_and_empty_parent(target: &Path, parent: &Path) -> Result<(), String> {
    if target.is_dir() {
        std::fs::remove_dir_all(target).map_err(|e| e.to_string())?;
    }
    if parent.is_dir()
        && std::fs::read_dir(parent).map(|mut it| it.next().is_none()).unwrap_or(false)
    {
        let _ = std::fs::remove_dir(parent);
    }
    Ok(())
}

fn place_extracted(pack: ModulePack, extracted: &Path, install_dir: &Path, data_dir: &Path) -> Result<(), String> {
    match pack {
        ModulePack::Transfer => {
            let src = extracted.join("Silky").join("send.exe");
            if !src.is_file() {
                return Err("send.exe not found in archive".into());
            }
            let dst_dir = install_dir.join("Silky");
            std::fs::create_dir_all(&dst_dir).map_err(|e| e.to_string())?;
            stop_processes_in(&dst_dir, &["send"])?;
            std::fs::copy(&src, dst_dir.join("send.exe")).map_err(|e| e.to_string())?;
        }
        ModulePack::Search => {
            let src_dir = extracted.join("Search");
            if !src_dir.join("Everything.exe").is_file() {
                return Err("Everything.exe not found in archive".into());
            }
            stop_processes_in(&data_dir.join("Tools").join(EVERYTHING_DIR_NAME), &["Everything"])?;
            copy_dir_recursive(&src_dir, &install_dir.join("Search"))?;
        }
        ModulePack::CpuTemp => {
            let src = extracted.join("CPU-Temp.exe");
            if !src.is_file() {
                return Err("CPU-Temp.exe not found in archive".into());
            }
            stop_processes_in(install_dir, &["CPU-Temp"])?;
            std::fs::copy(&src, install_dir.join("CPU-Temp.exe")).map_err(|e| e.to_string())?;
        }
        ModulePack::Battery => {
            let src_dir = extracted.join("Silky").join("Battery");
            if !src_dir.join("OrbitBattery.exe").is_file() {
                return Err("OrbitBattery.exe not found in archive".into());
            }
            let dst_dir = install_dir.join("Silky").join("Battery");
            std::fs::create_dir_all(&dst_dir).map_err(|e| e.to_string())?;
            stop_processes_in(&dst_dir, &["OrbitBattery"])?;
            copy_dir_recursive(&src_dir, &dst_dir)?;
        }
        ModulePack::Converter => {
            let src_dir = extracted.join("Silky").join("Convert");
            if !src_dir.join("OrbitConvert.exe").is_file() {
                return Err("OrbitConvert.exe not found in archive".into());
            }
            let dst_dir = install_dir.join("Silky").join("Convert");
            std::fs::create_dir_all(&dst_dir).map_err(|e| e.to_string())?;
            stop_processes_in(&dst_dir, &["OrbitConvert", "ffmpeg"])?;
            copy_dir_recursive(&src_dir, &dst_dir)?;
        }
        ModulePack::Sync => {
            let sync_src = extracted.join(SYNC_DIR_NAME);
            if !sync_src.join("syncthing.exe").is_file() {
                return Err("syncthing.exe not found in archive".into());
            }
            let tools_dir = data_dir.join("Tools");
            let sync_dst = tools_dir.join(SYNC_DIR_NAME);
            stop_processes_in(&sync_dst, &["syncthing"])?;
            copy_dir_recursive(&sync_src, &sync_dst)?;
            for doc in ["Syncthing.md", "LAN.txt", "Server.txt"] {
                let f = extracted.join(doc);
                if f.is_file() {
                    std::fs::copy(&f, install_dir.join(doc)).map_err(|e| e.to_string())?;
                }
            }
        }
        ModulePack::Files => {
            let src_dir = extracted.join("Files");
            let has_exe = src_dir.join("current").join("OrbitFiles.exe").is_file()
                || src_dir.join("current").join("rustyfiles.exe").is_file()
                || src_dir.join("OrbitFiles.exe").is_file()
                || src_dir.join("rustyfiles.exe").is_file();
            if !has_exe {
                return Err("File manager binary not found in archive".into());
            }
            let dst_dir = install_dir.join("Files");
            stop_processes_in(&dst_dir, &["OrbitFiles", "rustyfiles", "directlook", "rustyfiles-shellguard"])?;
            copy_dir_recursive(&src_dir, &dst_dir)?;
            let old_sg = dst_dir.join("current").join("rustyfiles-shellguard.exe");
            if old_sg.is_file() {
                let _ = std::fs::remove_file(old_sg);
            }
        }
        ModulePack::TaskManager => {
            let src_dir = extracted.join("TaskManager");
            let has_exe = src_dir.join("OrbitTaskManager.exe").is_file()
                || src_dir.join("Argus.exe").is_file();
            if !has_exe {
                return Err("Task Manager binary not found in archive".into());
            }
            let dst_dir = install_dir.join("TaskManager");
            stop_processes_in(&dst_dir, &["OrbitTaskManager", "Argus"])?;
            copy_dir_recursive(&src_dir, &dst_dir)?;
            if dst_dir.join("OrbitTaskManager.exe").is_file() && dst_dir.join("Argus.exe").is_file() {
                let _ = std::fs::remove_file(dst_dir.join("Argus.exe"));
            }
        }
    }
    Ok(())
}

pub fn install(pack: ModulePack, repo: &str, tag_hint: &str, target_page: Option<Page>, link: Link) {
    let result = (|| -> Result<(), String> {
        let (_tag, assets) = fetch_release_assets(repo, tag_hint)?;
        let asset_name = pack.asset_name();
        let asset = assets
            .iter()
            .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(asset_name))
            .ok_or_else(|| format!("Asset {asset_name} not found"))?;
        let asset_url = asset
            .get("browser_download_url")
            .or_else(|| asset.get("url"))
            .and_then(|u| u.as_str())
            .ok_or_else(|| "Missing asset URL".to_string())?;
        if !is_trusted_github_url(asset_url) {
            return Err("Untrusted asset URL".into());
        }
        let sums_url = assets
            .iter()
            .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("SHA256SUMS.txt"))
            .and_then(|a| {
                a.get("browser_download_url")
                    .or_else(|| a.get("url"))
                    .and_then(|u| u.as_str())
            })
            .filter(|u| is_trusted_github_url(u))
            .ok_or_else(|| "Missing SHA256SUMS.txt".to_string())?;

        let sums_bytes = download_asset_bytes(sums_url, MAX_SUMS_BYTES, |_| {})?;
        let sums_text = String::from_utf8_lossy(&sums_bytes);
        let expected_sha = parse_sha256_for_asset(&sums_text, asset_name)
            .ok_or_else(|| format!("SHA-256 missing for {asset_name}"))?;

        let total = asset.get("size").and_then(|s| s.as_u64()).unwrap_or(1).max(1);
        let mut last_pct: u8 = 0;
        let bytes = download_asset_bytes(asset_url, MAX_PACK_BYTES, |got| {
            let pct = ((got as u64).saturating_mul(100) / total).min(99) as u8;
            if pct >= last_pct.saturating_add(4) {
                last_pct = pct;
                link.send(Msg::ModuleProgress(pack, pct));
            }
        })?;

        let actual_sha = sha256_hex(&bytes)?;
        if actual_sha != expected_sha {
            return Err("SHA-256 mismatch".into());
        }

        link.send(Msg::ModuleStage(pack, true));

        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let stage = std::env::temp_dir().join(format!("SmoothOrbit-Mod-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
        let res = (|| {
            let zip_path = stage.join(asset_name);
            std::fs::write(&zip_path, &bytes).map_err(|e| e.to_string())?;
            let unpacked = stage.join("unpacked");
            extract_zip_safe(&zip_path, &unpacked)?;
            let inst_dir = exe_dir()?;
            let ddir = util::data_dir();
            place_extracted(pack, &unpacked, &inst_dir, &ddir)?;
            if pack == ModulePack::Files {
                let _ = set_files_default(true);
            }
            Ok(())
        })();
        let _ = std::fs::remove_dir_all(&stage);
        res
    })();

    link.send(Msg::ModuleDone(pack, target_page, true, result));
}

pub fn uninstall(pack: ModulePack, link: Link) {
    link.send(Msg::ModuleStage(pack, false));
    let result = (|| -> Result<(), String> {
        let inst_dir = exe_dir()?;
        let ddir = util::data_dir();
        match pack {
            ModulePack::Transfer => {
                let silky = inst_dir.join("Silky");
                stop_processes_in(&silky, &["send"])?;
                let send_exe = silky.join("send.exe");
                if send_exe.is_file() {
                    std::fs::remove_file(&send_exe).map_err(|e| e.to_string())?;
                }
                if silky.is_dir()
                    && std::fs::read_dir(&silky).map(|mut it| it.next().is_none()).unwrap_or(false)
                {
                    let _ = std::fs::remove_dir(&silky);
                }
            }
            ModulePack::Battery => {
                let silky = inst_dir.join("Silky");
                let bat = silky.join("Battery");
                stop_processes_in(&bat, &["OrbitBattery"])?;
                remove_dir_and_empty_parent(&bat, &silky)?;
            }
            ModulePack::Converter => {
                let silky = inst_dir.join("Silky");
                let conv = silky.join("Convert");
                stop_processes_in(&conv, &["OrbitConvert", "ffmpeg"])?;
                remove_dir_and_empty_parent(&conv, &silky)?;
            }
            ModulePack::Search => {
                let tools_ev = ddir.join("Tools").join(EVERYTHING_DIR_NAME);
                stop_processes_in(&tools_ev, &["Everything"])?;
                let search_dir = inst_dir.join("Search");
                if search_dir.is_dir() {
                    std::fs::remove_dir_all(&search_dir).map_err(|e| e.to_string())?;
                }
                if tools_ev.is_dir() {
                    let _ = std::fs::remove_dir_all(&tools_ev);
                }
            }
            ModulePack::CpuTemp => {
                let exe = inst_dir.join("CPU-Temp.exe");
                if exe.is_file() {
                    let _ = Command::new(&exe)
                        .arg("--uninstall")
                        .creation_flags(CREATE_NO_WINDOW.0)
                        .status();
                    std::thread::sleep(Duration::from_millis(300));
                    stop_processes_in(&inst_dir, &["CPU-Temp"])?;
                    std::fs::remove_file(&exe).map_err(|e| e.to_string())?;
                }
            }
            ModulePack::Sync => {
                let sync_dir = ddir.join("Tools").join(SYNC_DIR_NAME);
                stop_processes_in(&sync_dir, &["syncthing"])?;
                for doc in ["Syncthing.md", "LAN.txt", "Server.txt"] {
                    let f = inst_dir.join(doc);
                    if f.is_file() {
                        std::fs::remove_file(&f).map_err(|e| e.to_string())?;
                    }
                }
                if sync_dir.is_dir() {
                    std::fs::remove_dir_all(&sync_dir).map_err(|e| e.to_string())?;
                }
            }
            ModulePack::Files => {
                set_files_default(false)?;
                crate::install::set_warmup_task(crate::module_sync::FILES_TASK, Path::new(""), "", false)?;
                let files_dir = inst_dir.join("Files");
                stop_processes_in(&files_dir, &["OrbitFiles", "rustyfiles", "directlook", "rustyfiles-shellguard"])?;
                // Preserve user's settings.toml in data_dir backup before removing module files.
                let settings_toml = files_dir.join("data").join("settings.toml");
                if settings_toml.is_file() {
                    let backup_dir = ddir.join("Backups");
                    std::fs::create_dir_all(&backup_dir).map_err(|e| format!("backup settings dir: {e}"))?;
                    std::fs::copy(&settings_toml, backup_dir.join("files-settings.toml"))
                        .map_err(|e| format!("backup settings.toml: {e}"))?;
                }
                if files_dir.is_dir() {
                    std::fs::remove_dir_all(&files_dir).map_err(|e| e.to_string())?;
                }
            }
            ModulePack::TaskManager => {
                if taskmgr_system_integrated() || taskmgr_protected_exe().is_some() {
                    let _ = set_taskmgr_system(false);
                }
                crate::install::set_warmup_task(crate::module_sync::TASKMGR_TASK, Path::new(""), "", false)?;
                let tm_dir = inst_dir.join("TaskManager");
                stop_processes_in(&tm_dir, &["OrbitTaskManager", "Argus"])?;
                if tm_dir.is_dir() {
                    std::fs::remove_dir_all(&tm_dir).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(())
    })();
    link.send(Msg::ModuleDone(pack, None, false, result));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_metadata_is_unique_and_sized() {
        let mut names = std::collections::HashSet::new();
        for p in ModulePack::ALL {
            assert!(names.insert(p.asset_name()));
            assert!(p.asset_name().starts_with("Orbit-") && p.asset_name().ends_with(".zip"));
            assert!(p.approx_mb() > 0);
            assert!(p.disk_mb() >= p.approx_mb());
        }
        assert!(names.contains("Orbit-Battery.zip"));
        assert!(names.contains("Orbit-Converter.zip"));
        assert!(names.contains("Orbit-Files.zip"));
        assert!(names.contains("Orbit-TaskManager.zip"));
    }

    #[test]
    fn battery_and_converter_uninstall_independently() {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let root = std::env::temp_dir().join(format!("orbit-split-test-{}-{stamp}", std::process::id()));
        let silky = root.join("Silky");
        let bat = silky.join("Battery");
        let conv = silky.join("Convert");
        std::fs::create_dir_all(&bat).unwrap();
        std::fs::create_dir_all(&conv).unwrap();
        std::fs::write(silky.join("send.exe"), b"send").unwrap();
        std::fs::write(bat.join("OrbitBattery.exe"), b"bat").unwrap();
        std::fs::write(conv.join("OrbitConvert.exe"), b"conv").unwrap();

        remove_dir_and_empty_parent(&bat, &silky).unwrap();
        assert!(!bat.exists());
        assert!(conv.join("OrbitConvert.exe").is_file());
        assert!(silky.join("send.exe").is_file());

        remove_dir_and_empty_parent(&conv, &silky).unwrap();
        assert!(!conv.exists());
        assert!(silky.join("send.exe").is_file());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn native_process_path_matching() {
        let dir = Path::new(r"C:\Apps\SmoothOrbit\Files");
        assert!(path_is_inside(Path::new(r"c:\apps\smoothorbit\files\current\OrbitFiles.exe"), dir));
        assert!(!path_is_inside(Path::new(r"C:\Apps\SmoothOrbit\FilesBackup\OrbitFiles.exe"), dir));
        assert!(!path_is_inside(Path::new(r"C:\Other\OrbitFiles.exe"), dir));
        let me = std::env::current_exe().unwrap();
        assert!(is_exe_running(&me));
        assert!(!is_exe_running(Path::new(r"C:\NoSuchOrbitDir\missing-orbit-helper.exe")));
    }

    #[test]
    fn open_verified_taskmgr_exe_rejects_untrusted_paths() {
        assert!(open_verified_taskmgr_exe(Path::new(r"C:\Temp\OrbitTaskManager.exe")).is_none());
        if let Ok(inst_dir) = exe_dir() {
            assert!(open_verified_taskmgr_exe(&inst_dir.join("TaskManager").join("Other.exe")).is_none());
            assert!(open_verified_taskmgr_exe(&inst_dir.join("OrbitTaskManager.exe")).is_none());
        }
    }

    #[test]
    fn removing_last_pack_cleans_empty_silky_dir() {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let root = std::env::temp_dir().join(format!("orbit-empty-test-{}-{stamp}", std::process::id()));
        let silky = root.join("Silky");
        let bat = silky.join("Battery");
        std::fs::create_dir_all(&bat).unwrap();
        std::fs::write(bat.join("OrbitBattery.exe"), b"bat").unwrap();

        remove_dir_and_empty_parent(&bat, &silky).unwrap();
        assert!(!silky.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
