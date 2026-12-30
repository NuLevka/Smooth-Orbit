//! Open windows: which there are, whose they are, and what can be done with them.
use crate::util::{file_stem, hwnd, id, process_path, reg_keys, reg_text, text};
use crate::Post;
use smooth_core::layout::land;
use smooth_core::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch, CLSCTX_ALL, COINIT_APARTMENTTHREADED, DISPATCH_PROPERTYGET, DISPPARAMS};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    pub title: String,
    /// The app's own id if it has one.
    pub aumid: String,
    pub exe: String,
    pub pid: u32,
    pub minimized: bool,
    pub monitor: isize,
}

#[derive(Clone)]
struct Owner {
    aumid: String,
    exe: String,
    pid: u32,
}

/// Remembers who owns which window, so listing them is cheap.
#[derive(Default)]
pub struct Lister {
    owners: RefCell<HashMap<isize, Owner>>,
}

fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4);
    }
    v != 0
}
pub fn title(h: isize) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd(h), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// A transparent window that lets clicks through.
fn click_through(ex: WINDOW_EX_STYLE) -> bool {
    ex.contains(WS_EX_TRANSPARENT | WS_EX_LAYERED)
}
/// Overlays that never take focus or clicks do not count as full-screen apps.
fn overlay_style(ex: WINDOW_EX_STYLE) -> bool {
    click_through(ex) || ex.contains(WS_EX_NOACTIVATE)
}

/// Would the taskbar show it?
fn on_taskbar(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if click_through(ex) {
            return false;
        }
        let forced = ex.contains(WS_EX_APPWINDOW);
        if !forced && (ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
            return false;
        }
        // Apps may ask the taskbar to leave a window out.
        if !GetPropW(h, w!("ITaskList_Deleted")).is_invalid() || cloaked(h) {
            return false;
        }
        !matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Shell_SystemDialogProxy")
    }
}

fn window_aumid(h: HWND) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let t = v.to_string();
        (!t.is_empty()).then_some(t)
    }
}
fn process_aumid(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 256], 256u32);
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr())));
        let _ = CloseHandle(p);
        r.is_ok().then(|| text(&b))
    }
}
fn owner_of(h: HWND) -> Owner {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // Store apps live inside a frame that belongs to someone else.
        if class(h) == "ApplicationFrameWindow" {
            if let Ok(c) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) {
                GetWindowThreadProcessId(c, Some(&mut pid));
            }
        }
        Owner { aumid: window_aumid(h).or_else(|| process_aumid(pid)).unwrap_or_default(), exe: process_path(pid).unwrap_or_default(), pid }
    }
}

impl Lister {
    /// Front to back.
    pub fn list(&self) -> Vec<Win> {
        unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
            unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
            true.into()
        }
        let mut all: Vec<HWND> = Vec::with_capacity(256);
        unsafe {
            let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
        }
        let mut owners = self.owners.borrow_mut();
        let out: Vec<Win> = all
            .into_iter()
            .filter(|h| on_taskbar(*h))
            .filter_map(|h| {
                let t = title(id(h));
                if t.is_empty() {
                    return None;
                }
                let o = owners.entry(id(h)).or_insert_with(|| owner_of(h)).clone();
                let monitor = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize };
                Some(Win { hwnd: id(h), title: t, aumid: o.aumid, exe: o.exe, pid: o.pid, minimized: unsafe { IsIconic(h).as_bool() }, monitor })
            })
            .collect();
        let live: std::collections::HashSet<isize> = out.iter().map(|w| w.hwnd).collect();
        owners.retain(|h, _| live.contains(h));
        out
    }
}

pub fn foreground() -> isize {
    unsafe { id(GetForegroundWindow()) }
}
/// The window itself, or the main one if it is a dialog of it.
pub fn root_owner(h: isize) -> isize {
    unsafe { id(GetAncestor(hwnd(h), GA_ROOTOWNER)) }
}
pub fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
pub fn exists(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}
pub fn activate(h: isize) {
    unsafe {
        let w = hwnd(h);
        // Windows refuses this for programs that run as administrator, but lets us switch to them,
        // which brings them back as well.
        if IsIconic(w).as_bool() && !ShowWindowAsync(w, SW_RESTORE).as_bool() {
            crate::util::earn_foreground();
            SwitchToThisWindow(w, true);
        }
    }
    front(h);
}
/// Give it the keyboard, whatever state it is in.
pub fn front(h: isize) {
    crate::util::earn_foreground();
    unsafe {
        // Bring its open dialog, if there is one.
        let _ = SetForegroundWindow(GetLastActivePopup(hwnd(h)));
    }
}

/// Let whoever wants to come to the front, as far as this is ours to give.
pub fn let_forward() {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Where a window ends up when it is dropped somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub monitor: isize,
    /// What will be seen of it, on the desktop.
    pub seen: Rect,
    /// Its real place, which includes the invisible edges that are there to be grabbed.
    place: Rect,
    maximized: bool,
}
fn from(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
/// Where window `h` goes when it is dropped at that point of the desktop. A maximised one stays
/// maximised and a full-screen one full-screen, so on the screen they are on they go nowhere.
/// Others keep their size.
pub fn landing(h: isize, x: i32, y: i32) -> Option<Landing> {
    unsafe {
        let w = hwnd(h);
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let info = |m: HMONITOR| {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(m, &mut i).as_bool().then_some(i)
        };
        let dpi = |m: HMONITOR| {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            x as f32
        };
        let (was, to) = (MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST));
        let (old, new) = (info(was)?, info(to)?);
        let hidden = IsIconic(w).as_bool();
        let maximized = IsZoomed(w).as_bool() || hidden && p.flags.contains(WPF_RESTORETOMAXIMIZED);
        if maximized && !hidden && was == to {
            return None;
        }
        let mut place = from(p.rcNormalPosition);
        let mut edges = [0.0; 4];
        if !hidden && !maximized {
            let mut r = RECT::default();
            GetWindowRect(w, &mut r).ok()?;
            place = from(r);
            if r == old.rcMonitor {
                let all = from(new.rcMonitor);
                return (was != to).then_some(Landing { monitor: id_of(to), seen: all, place: all, maximized });
            }
            let mut q = RECT::default();
            if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_ok() {
                edges = [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e.max(0) as f32);
            }
        }
        let k = dpi(to) / dpi(was);
        let [l, t, r, b] = edges;
        let seen = land(((place.w - l - r) * k, (place.h - t - b) * k), (x as f32, y as f32), from(new.rcWork));
        let place = rect(seen.x - l * k, seen.y - t * k, seen.w + (l + r) * k, seen.h + (t + b) * k);
        Some(Landing { monitor: id_of(to), seen: if maximized { from(new.rcWork) } else { seen }, place, maximized })
    }
}
/// Move it there. `false` when Windows does not allow it, because the program
/// runs as administrator. A program that hangs moves when it is back.
pub fn move_to(h: isize, l: &Landing) -> bool {
    unsafe {
        let (w, r) = (hwnd(h), l.place);
        if IsIconic(w).as_bool() || IsZoomed(w).as_bool() {
            let p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                flags: WPF_ASYNCWINDOWPLACEMENT,
                showCmd: SW_SHOWNOACTIVATE.0 as u32,
                rcNormalPosition: RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 },
                ..Default::default()
            };
            if SetWindowPlacement(w, &p).is_err() {
                return false;
            }
        }
        // On a screen with another scale it changes its size by itself, so it is told twice.
        for _ in 0..2 {
            if SetWindowPos(w, None, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_err() {
                return false;
            }
        }
        if l.maximized {
            let _ = ShowWindowAsync(w, SW_MAXIMIZE);
        }
        true
    }
}
fn id_of(m: HMONITOR) -> isize {
    m.0 as isize
}
pub fn minimize(h: isize) {
    unsafe {
        // A program that runs as administrator does not take this from us, but it does take the command of its own menu.
        if !ShowWindowAsync(hwnd(h), SW_MINIMIZE).as_bool() {
            let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
        }
    }
}
pub fn close(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
    }
}
pub const DWM_BORDER_NONE: u32 = 0xFFFF_FFFE;
pub const DWM_BORDER_DEFAULT: u32 = 0xFFFF_FFFF;

pub fn rgb_to_colorref(rgb: u32) -> u32 {
    ((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff)
}

pub fn set_window_border(h: isize, color_attr: u32) {
    let w = hwnd(h);
    if w.is_invalid() || h == 0 {
        return;
    }
    unsafe {
        let _ = DwmSetWindowAttribute(
            w,
            DWMWINDOWATTRIBUTE(34), // DWMWA_BORDER_COLOR
            &color_attr as *const u32 as _,
            size_of::<u32>() as u32,
        );
    }
}

pub fn toggle_topmost(h: isize, accent_rgb: u32, restore_invisible: bool) -> Option<bool> {
    let w = hwnd(h);
    if w.is_invalid() || h == 0 {
        return None;
    }
    let p = pid(w);
    if p == 0 || p == std::process::id() || is_shell(p) {
        return None;
    }
    unsafe {
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        let now_top = ex & WS_EX_TOPMOST.0 == 0;
        let insert = if now_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
        if SetWindowPos(w, Some(insert), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).is_err() {
            return None;
        }
        let border = if now_top {
            rgb_to_colorref(accent_rgb)
        } else if restore_invisible {
            DWM_BORDER_NONE
        } else {
            DWM_BORDER_DEFAULT
        };
        set_window_border(h, border);
        Some(now_top)
    }
}

pub fn apply_borderless_all(invisible: bool, pinned: &std::collections::HashSet<isize>) {
    let attr = if invisible { DWM_BORDER_NONE } else { DWM_BORDER_DEFAULT };
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let (attr, pinned) = &*(l.0 as *const (u32, &std::collections::HashSet<isize>));
        let id = id_of_hwnd(h);
        if IsWindowVisible(h).as_bool() && !pinned.contains(&id) {
            let p = pid(h);
            if p != 0 && p != std::process::id() && !is_shell(p) {
                set_window_border(id, *attr);
            }
        }
        TRUE
    }
    fn id_of_hwnd(h: HWND) -> isize { h.0 as isize }
    let ctx = (attr, pinned);
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&ctx as *const _ as isize));
    }
}
pub fn hung(h: isize) -> bool {
    unsafe { IsHungAppWindow(hwnd(h)).as_bool() }
}
/// The process that draws the desktop.
pub fn is_shell(pid: u32) -> bool {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut p)) };
    pid == 0 || pid == p
}
/// End a program, but never the desktop.
pub fn end_task(pid: u32) -> bool {
    !is_shell(pid) && end(pid)
}
pub fn end(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
        let r = TerminateProcess(p, 1).is_ok();
        let _ = CloseHandle(p);
        r
    }
}
/// Retain the same handles from validation through termination and wait.
pub fn stop_for_restart(windows:&[Win])->std::result::Result<(),&'static str>{
    struct Held(HANDLE);
    impl Drop for Held{fn drop(&mut self){unsafe{let _=CloseHandle(self.0);}}}
    let mut held=HashMap::new();
    let denied="Windows не разрешила перезапуск";
    let stale="Окно изменилось, повтори команду";
    if windows.is_empty(){return Err(stale)}
    unsafe{
        for w in windows{
            let pid=w.pid;
            if pid<=4 || pid==std::process::id() || is_shell(pid){return Err(denied)}
            if let std::collections::hash_map::Entry::Vacant(slot)=held.entry(pid){
                let rights=PROCESS_TERMINATE|PROCESS_QUERY_LIMITED_INFORMATION|PROCESS_ACCESS_RIGHTS(0x00100000);
                let handle=Held(OpenProcess(rights,false,pid).map_err(|_|denied)?);
                let path=process_path(pid).ok_or(denied)?;
                let leaf=path.rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
                if matches!(leaf.as_str(),"applicationframehost.exe"|"explorer.exe"|"shellexperiencehost.exe"|"svchost.exe"|"dwm.exe"|"sihost.exe"|"runtimebroker.exe"|"startmenuexperiencehost.exe"|"smooth.exe"){return Err(denied)}
                if !w.exe.is_empty() && !path.eq_ignore_ascii_case(&w.exe){return Err(stale)}
                slot.insert(handle);
            }
            let mut actual=0;
            GetWindowThreadProcessId(hwnd(w.hwnd),Some(&mut actual));
            if actual!=pid{return Err(stale)}
        }
        for h in held.values(){
            if WaitForSingleObject(h.0,0)!=WAIT_OBJECT_0 && TerminateProcess(h.0,1).is_err(){return Err(denied)}
        }
        let start=Instant::now();
        for h in held.values(){
            let left=Duration::from_secs(8).saturating_sub(start.elapsed());
            if WaitForSingleObject(h.0,left.as_millis() as u32)!=WAIT_OBJECT_0{return Err("Приложение ещё не завершилось")}
        }
    }
    Ok(())
}
pub fn elevated(pid: u32) -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let mut t = HANDLE::default();
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0;
        let ok = OpenProcessToken(p, TOKEN_QUERY, &mut t).is_ok() && GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(t);
        let _ = CloseHandle(p);
        !ok || e.TokenIsElevated != 0
    }
}

fn is_fullscreen_window(class: &str, style: WINDOW_STYLE, zoomed: bool, r: RECT, q: RECT) -> bool {
    if matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "IslandWindow" | "Windows.UI.Core.CoreWindow" | "ForegroundStaging" | "MultitaskingViewFrame") {
        return false;
    }
    // Programs that draw their own title bar clear `WS_CAPTION`, or resize to `rcWork` without
    // `WS_MAXIMIZE`, and while the taskbar is hidden `rcWork` is the whole screen.
    // Being maximised alone says nothing: a browser that was maximised still is while it plays a video in full
    // screen, but it has taken its frame off.
    let resizable = style.contains(WS_THICKFRAME);
    let maximised = zoomed || style.contains(WS_MAXIMIZE);
    if maximised && (resizable || style.contains(WS_CAPTION)) || resizable && !style.contains(WS_POPUP) {
        return false;
    }
    r.left <= q.left && r.top <= q.top && r.right >= q.right && r.bottom >= q.bottom
}

fn is_capture_overlay(exe: &str) -> bool {
    let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_ascii_lowercase();
    matches!(
        name.as_str(),
        "screenclippinghost.exe"
            | "snippingtool.exe"
            | "screensketch.exe"
            | "sharex.exe"
            | "greenshot.exe"
            | "lightshot.exe"
            | "flameshot.exe"
            | "snipaste.exe"
            | "pixpin.exe"
            | "picpick.exe"
    )
}

/// The monitor a window covers completely, taskbar area included.
pub fn fullscreen(h: isize) -> Option<isize> {
    unsafe {
        let w = hwnd(h);
        if h == 0 || !IsWindowVisible(w).as_bool() || cloaked(w) {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return None;
        }
        let cls = class(w);
        if cls == "ApplicationFrameWindow" {
            if let Ok(c) = FindWindowExW(Some(w), None, w!("Windows.UI.Core.CoreWindow"), None) {
                GetWindowThreadProcessId(c, Some(&mut pid));
            }
        }
        if process_path(pid).is_some_and(|p| is_capture_overlay(&p)) {
            return None;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
        if overlay_style(ex) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut i).as_bool() {
            return None;
        }
        let style = WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32);
        is_fullscreen_window(&cls, style, IsZoomed(w).as_bool(), r, i.rcMonitor).then_some(m.0 as isize)
    }
}
/// Monitor handle containing window `h`, or `0` if none.
pub fn monitor_of(h: isize) -> isize {
    if h == 0 {
        return 0;
    }
    unsafe { MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONULL).0 as isize }
}

/// The monitors filled with the picture of a smaller game via Lossless Scaling.
pub fn scaled() -> Vec<isize> {
    let mut windows: Vec<HWND> = Vec::new();
    unsafe extern "system" fn collect(h: HWND, p: LPARAM) -> BOOL {
        (*(p.0 as *mut Vec<HWND>)).push(h);
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize));
    }
    let on = |w: HWND| unsafe {
        let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
        if !ex.contains(WS_EX_TOPMOST) || !IsWindowVisible(w).as_bool() || cloaked(w) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let there = GetMonitorInfoW(m, &mut i).as_bool()
            && is_fullscreen_window(&class(w), WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32), IsZoomed(w).as_bool(), r, i.rcMonitor);
        (there && crate::util::process_path(pid(w)).is_some_and(|exe| is_scaler(&exe))).then_some(m.0 as isize)
    };
    windows.into_iter().filter_map(on).collect()
}
fn is_scaler(exe: &str) -> bool {
    crate::util::file_stem(exe).eq_ignore_ascii_case("LosslessScaling")
}

/// Does what is visible of a window reach into this part of a monitor (`left, top, right, bottom`)?
pub fn reaches(h: isize, monitor: isize, (l, t, r, b): (i32, i32, i32, i32)) -> bool {
    unsafe {
        let w = hwnd(h);
        // A maximised window hangs a little over the edges, into the next monitor.
        if IsZoomed(w).as_bool() && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST).0 as isize != monitor {
            return false;
        }
        let mut q = RECT::default();
        // Without the invisible edges that are there to be grabbed.
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() && GetWindowRect(w, &mut q).is_err() {
            return false;
        }
        q.left < r && q.right > l && q.top < b && q.bottom > t
    }
}
/// Windows itself says a full-screen game is running.
pub fn game_running() -> bool {
    unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
}
/// Windows keeps a list of the games it has seen, for its Game Bar and Game Mode. It knows those that come from no shop
/// and those that fill the screen with an ordinary window. `exe` is a full path in small letters.
pub fn listed_game(exe: &str) -> bool {
    const LIST: &str = r"System\GameConfigStore\Children";
    /// A game started for the first time may join the list a moment later, so a no is asked about again.
    const AGAIN: Duration = Duration::from_secs(5);
    thread_local!(static LAST: RefCell<(String, bool, Option<Instant>)> = const { RefCell::new((String::new(), false, None)) });
    if exe.is_empty() {
        return false;
    }
    LAST.with_borrow_mut(|last| {
        if last.0 != exe || !last.1 && last.2.is_none_or(|t| t.elapsed() > AGAIN) {
            let yes = reg_keys(HKEY_CURRENT_USER, LIST).iter().any(|k| reg_text(HKEY_CURRENT_USER, &format!("{LIST}\\{k}"), "MatchedExeFullPath").is_some_and(|p| p.to_lowercase() == exe));
            *last = (exe.into(), yes, Some(Instant::now()));
        }
        last.1
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// Something appeared, disappeared, moved between desktops, was dropped somewhere or minimised.
    List,
    /// Another process took the foreground.
    Foreground,
    /// The window in front moved or changed size; only with `FOLLOW`.
    Moved,
    /// A taskbar window of Explorer was shown.
    Taskbar,
    /// A top-level Explorer (`CabinetWClass`) window appeared or became foreground.
    ExplorerWindow(isize),
    Shown(isize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExplorerRedirect {
    Home,
    Path(String),
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Decides whether an Explorer `CabinetWClass` window should be redirected to Orbit Files.
/// Returns `None` for Control Panel, Recycle Bin, Network, Printers, Fonts, and unknown CLSIDs.
pub fn classify_explorer_location(url: &str, title: &str) -> Option<ExplorerRedirect> {
    let u = url.trim();
    let mut t = title.trim().to_lowercase();
    for suffix in [" — проводник", " - проводник", " — file explorer", " - file explorer"] {
        if let Some(stripped) = t.strip_suffix(suffix) {
            t = stripped.trim().to_string();
        }
    }
    let u_low = u.to_ascii_lowercase();

    if u_low.starts_with("file:///") {
        let rest = &u["file:///".len()..];
        let decoded = percent_decode(rest).replace('/', "\\");
        let path = decoded.trim_end_matches('\\');
        if path.len() >= 2 && path.as_bytes()[1] == b':' {
            let final_path = if path.len() == 2 { format!("{path}\\") } else { path.to_string() };
            return Some(ExplorerRedirect::Path(final_path));
        }
        if !path.is_empty() {
            return Some(ExplorerRedirect::Path(decoded));
        }
        return Some(ExplorerRedirect::Home);
    }
    if u_low.starts_with("file://") {
        let rest = &u["file://".len()..];
        let decoded = percent_decode(rest).replace('/', "\\");
        if !decoded.is_empty() {
            return Some(ExplorerRedirect::Path(format!(r"\\{decoded}")));
        }
    }

    // Explicit CLSID checks.
    if u_low.contains("::{20d04fe0-3aea-1069-a2d8-08002b30309d}")
        || u_low.contains("::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}")
    {
        return Some(ExplorerRedirect::Home);
    }
    if u_low.contains("::{") || u_low.starts_with("shell:") {
        return None;
    }

    // Never hijack system applets / virtual folders when URL is empty.
    const BLOCKED_TITLES: &[&str] = &[
        "панель управления",
        "control panel",
        "корзина",
        "recycle bin",
        "сеть",
        "network",
        "шрифты",
        "fonts",
        "принтеры",
        "устройства и принтеры",
        "devices and printers",
        "программы и компоненты",
        "programs and features",
        "администрирование",
        "administrative tools",
        "система",
        "system",
    ];
    if BLOCKED_TITLES.iter().any(|b| t == *b || t.contains(b)) {
        return None;
    }

    const HOME_TITLES: &[&str] = &[
        "главная",
        "home",
        "проводник",
        "file explorer",
        "этот компьютер",
        "this pc",
        "быстрый доступ",
        "quick access",
        "галерея",
        "gallery",
    ];
    if u.is_empty() && HOME_TITLES.iter().any(|h| t == *h) {
        return Some(ExplorerRedirect::Home);
    }
    None
}

unsafe fn dispatch_get(disp: &IDispatch, name: &str) -> Option<VARIANT> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let ptr = PCWSTR(wide.as_ptr());
    let mut dispid = 0i32;
    if disp.GetIDsOfNames(&GUID::zeroed(), &ptr, 1, 0, &mut dispid).is_err() {
        return None;
    }
    let params = DISPPARAMS::default();
    let mut out = VARIANT::default();
    disp.Invoke(dispid, &GUID::zeroed(), 0, DISPATCH_PROPERTYGET, &params, Some(&mut out), None, None).ok()?;
    Some(out)
}

unsafe fn variant_i64(v: &VARIANT) -> Option<i64> {
    use windows::Win32::System::Variant::{VariantChangeType, VAR_CHANGE_FLAGS, VT_I8};
    let mut dst = VARIANT::default();
    VariantChangeType(&mut dst, v, VAR_CHANGE_FLAGS(0), VT_I8).ok()?;
    let raw = i64::try_from(&dst).ok()?;
    Some(raw)
}

unsafe fn variant_string(v: &VARIANT) -> String {
    BSTR::try_from(v).map(|b| b.to_string()).unwrap_or_default()
}

fn is_explorer_process(h: HWND) -> bool {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    if pid == 0 {
        return false;
    }
    process_path(pid).is_some_and(|p| p.to_ascii_lowercase().ends_with(r"\explorer.exe"))
}

/// Resolves an open `CabinetWClass` window owned by `explorer.exe` via `IShellWindows`.
/// Must be called on a worker thread (handles its own COM STA init/uninit).
pub fn explorer_window_target(hwnd_id: isize) -> Option<ExplorerRedirect> {
    let h = hwnd(hwnd_id);
    if !unsafe { IsWindow(Some(h)).as_bool() } {
        return None;
    }
    if class(h) != "CabinetWClass" || !is_explorer_process(h) {
        return None;
    }
    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let _guard = ComGuard(hr.is_ok());

    let shell_windows: IShellWindows = match unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) } {
        Ok(sw) => sw,
        Err(_) => return None,
    };

    for attempt in 0..25 {
        if !unsafe { IsWindow(Some(h)).as_bool() } {
            return None;
        }
        if !unsafe { IsWindowVisible(h).as_bool() } {
            std::thread::sleep(Duration::from_millis(40));
            continue;
        }
        let count = unsafe { shell_windows.Count().unwrap_or(0) };
        for i in 0..count {
            let item = match unsafe { shell_windows.Item(&VARIANT::from(i)) } {
                Ok(it) => it,
                Err(_) => continue,
            };
            let Some(hwnd_var) = (unsafe { dispatch_get(&item, "HWND") }) else { continue };
            let Some(item_hwnd) = (unsafe { variant_i64(&hwnd_var) }) else { continue };
            if item_hwnd as isize != hwnd_id {
                continue;
            }
            let url = unsafe { dispatch_get(&item, "LocationURL").map(|v| variant_string(&v)).unwrap_or_default() };
            let title = unsafe { dispatch_get(&item, "LocationName").map(|v| variant_string(&v)).unwrap_or_default() };
            if let Some(target) = classify_explorer_location(&url, &title) {
                return Some(target);
            }
            // If it already has a non-empty URL or non-empty title that we explicitly rejected, stop retrying immediately.
            if !url.trim().is_empty() || !title.trim().is_empty() {
                return None;
            }
        }
        if attempt < 24 {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    None
}

pub fn close_window(hwnd_id: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(hwnd_id)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// Report `Change::Moved` as well.
pub static FOLLOW: AtomicBool = AtomicBool::new(false);
/// While a window is dragged it moves with every step of the mouse; this often is enough.
const MOVES: Duration = Duration::from_millis(50);

thread_local! {
    static POST: RefCell<Option<Post<Change>>> = const { RefCell::new(None) };
    static FOLLOWED: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
    static MOVED: Cell<Option<Instant>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Watch for what the shell hook does not report. Runs on its own thread; costs nothing while nothing happens.
pub fn watch(post: Post<Change>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
            return;
        }
        let mut explorer_hwnd: Option<isize> = None;
        let what = match ev {
            EVENT_SYSTEM_FOREGROUND => {
                follow(h);
                if class(h) == "CabinetWClass" {
                    explorer_hwnd = Some(id(h));
                }
                Change::Foreground
            }
            // It may be on another screen now, which changes the list.
            EVENT_SYSTEM_MOVESIZEEND => Change::List,
            EVENT_OBJECT_LOCATIONCHANGE => {
                let now = Instant::now();
                if unsafe { GetAncestor(h, GA_ROOT) } != h || MOVED.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                MOVED.set(Some(now));
                Change::Moved
            }
            EVENT_OBJECT_SHOW => {
                let cls = class(h);
                if cls == "CabinetWClass" && unsafe { GetAncestor(h, GA_ROOT) } == h {
                    Change::ExplorerWindow(id(h))
                } else if matches!(cls.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                    // Explorer may show it as often as we hide it. Whoever hears of it looks again a little later.
                    let now = Instant::now();
                    if SHOWN.get().is_some_and(|t| now - t < MOVES) {
                        return;
                    }
                    SHOWN.set(Some(now));
                    Change::Taskbar
                } else if unsafe { GetAncestor(h, GA_ROOT) } == h {
                    Change::Shown(id(h))
                } else {
                    return;
                }
            }
            _ => Change::List,
        };
        POST.with_borrow(|p| {
            if let Some(p) = p {
                p(what);
                if let Some(eh) = explorer_hwnd {
                    p(Change::ExplorerWindow(eh));
                }
            }
        });
    }
    /// Places are reported for everything that moves, the pointer included, so listen to one thread only.
    fn follow(h: HWND) {
        unsafe {
            if let Some(old) = FOLLOWED.take() {
                let _ = UnhookWinEvent(old);
            }
            if FOLLOW.load(Relaxed) {
                let thread = GetWindowThreadProcessId(h, None);
                if thread != 0 {
                    let e = EVENT_OBJECT_LOCATIONCHANGE;
                    FOLLOWED.set(Some(SetWinEventHook(e, e, None, Some(hook), 0, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)));
                }
            }
        }
    }
    crate::util::thread("windows", move || unsafe {
        POST.set(Some(post));
        for (a, b) in [
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW),
        ] {
            SetWinEventHook(a, b, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        follow(GetForegroundWindow());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
}

/// A readable name for a program without one: its file description, else the file name.
pub fn describe(exe: &str) -> String {
    use windows::Win32::Storage::FileSystem::*;
    let read = || unsafe {
        let p = HSTRING::from(exe);
        let n = GetFileVersionInfoSizeW(&p, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut q, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as _, w!(r"\VarFileInfo\Translation"), &mut q, &mut len).as_bool() || len < 4 {
            return None;
        }
        let t = std::slice::from_raw_parts(q as *const u16, 2);
        let key = HSTRING::from(format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as _, &key, &mut q, &mut len).as_bool() || len < 2 {
            return None;
        }
        let s = text(std::slice::from_raw_parts(q as *const u16, len as usize));
        (!s.trim().is_empty()).then(|| s.trim().to_string())
    };
    read().unwrap_or_else(|| file_stem(exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_windows_never_saw_as_a_game_is_not_listed() {
        assert!(!listed_game(""));
        assert!(!listed_game(r"c:\windows\explorer.exe"));
    }
    #[test]
    #[ignore = "needs a computer that has played something"]
    fn games_windows_has_seen_are_listed() {
        let list = r"System\GameConfigStore\Children";
        let all: Vec<_> = reg_keys(HKEY_CURRENT_USER, list).iter().filter_map(|k| reg_text(HKEY_CURRENT_USER, &format!("{list}\\{k}"), "MatchedExeFullPath")).collect();
        assert!(!all.is_empty());
        for p in all {
            assert!(listed_game(&p.to_lowercase()), "{p}");
        }
    }
    #[test]
    fn borderless_maximised_windows_are_not_full_screen() {
        let screen = RECT { left: 0, top: 0, right: 2560, bottom: 1600 };
        let over = RECT { left: -7, top: -7, right: 2567, bottom: 1607 };
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP, false, screen, screen));
        assert!(is_fullscreen_window("UnityWndClass", WINDOW_STYLE(0), false, screen, screen));
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_MAXIMIZE | WS_SYSMENU, true, screen, screen), "a video in a browser that was maximised");
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE, true, over, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP | WS_THICKFRAME | WS_MAXIMIZE, true, screen, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_THICKFRAME, false, screen, screen));
        assert!(!is_fullscreen_window("IslandWindow", WS_POPUP, false, screen, screen));
        assert!(!is_fullscreen_window("Windows.UI.Core.CoreWindow", WS_POPUP, false, screen, screen));
    }
    #[test]
    fn capture_overlays_are_not_fullscreen_apps() {
        assert!(is_capture_overlay(r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS\ScreenClippingHost.exe"));
        assert!(is_capture_overlay(r"C:\Program Files\WindowsApps\Microsoft.ScreenSketch\SnippingTool\SnippingTool.exe"));
        assert!(is_capture_overlay("ShareX.exe"));
        assert!(is_capture_overlay("FLAMESHOT.EXE"));
        assert!(!is_capture_overlay(r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
        assert!(!is_capture_overlay("vlc.exe"));
        assert!(!is_capture_overlay(""));
    }
    #[test]
    fn one_program_scales_games() {
        assert!(is_scaler(r"C:\SteamLibrary\steamapps\common\Lossless Scaling\LosslessScaling.exe"));
        assert!(is_scaler(r"d:\losslessscaling.exe"));
        for other in [r"C:\Discord\Discord.exe", r"C:\Games\FakeLosslessScaling.exe", ""] {
            assert!(!is_scaler(other), "{other}");
        }
    }
    #[test]
    fn explorer_location_classifier_handles_paths_home_and_skips_system_applets() {
        assert_eq!(
            classify_explorer_location("file:///C:/Users/Public/Test%20Dir", "Test Dir"),
            Some(ExplorerRedirect::Path(r"C:\Users\Public\Test Dir".into()))
        );
        assert_eq!(
            classify_explorer_location("file:///C:/", "Local Disk (C:)"),
            Some(ExplorerRedirect::Path(r"C:\".into()))
        );
        assert_eq!(
            classify_explorer_location("file:///D:/%D0%9F%D0%B0%D0%BF%D0%BA%D0%B0", "Папка"),
            Some(ExplorerRedirect::Path(r"D:\Папка".into()))
        );
        assert_eq!(
            classify_explorer_location("file://server/share/docs", "docs"),
            Some(ExplorerRedirect::Path(r"\\server\share\docs".into()))
        );
        assert_eq!(classify_explorer_location("", "Главная"), Some(ExplorerRedirect::Home));
        assert_eq!(classify_explorer_location("", "Home"), Some(ExplorerRedirect::Home));
        assert_eq!(classify_explorer_location("", "Этот компьютер"), Some(ExplorerRedirect::Home));
        assert_eq!(classify_explorer_location("", "This PC"), Some(ExplorerRedirect::Home));
        assert_eq!(classify_explorer_location("", "Проводник"), Some(ExplorerRedirect::Home));
        assert_eq!(classify_explorer_location("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", ""), Some(ExplorerRedirect::Home));
        assert_eq!(classify_explorer_location("::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}", ""), Some(ExplorerRedirect::Home));

        // Must NOT hijack system applets or virtual folders.
        assert_eq!(classify_explorer_location("", "Панель управления"), None);
        assert_eq!(classify_explorer_location("", "Control Panel"), None);
        assert_eq!(classify_explorer_location("", "Корзина"), None);
        assert_eq!(classify_explorer_location("", "Recycle Bin"), None);
        assert_eq!(classify_explorer_location("", "Сеть"), None);
        assert_eq!(classify_explorer_location("", "Network"), None);
        assert_eq!(classify_explorer_location("", "Шрифты"), None);
        assert_eq!(classify_explorer_location("::{26EE0668-A00A-44D7-9371-BEB064C98683}", "Control Panel"), None);
        assert_eq!(classify_explorer_location("::{645FF040-5081-101B-9F08-00AA002F954E}", "Recycle Bin"), None);
        assert_eq!(classify_explorer_location("shell:ControlPanelFolder", "Control Panel"), None);
    }
    #[test]
    fn click_through_and_overlay_styles() {
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST));
        assert!(!click_through(WS_EX_TRANSPARENT));
        assert!(!click_through(WS_EX_LAYERED));
        assert!(!click_through(WINDOW_EX_STYLE(0)));
        assert!(overlay_style(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(overlay_style(WS_EX_NOACTIVATE));
        assert!(!overlay_style(WS_EX_TOOLWINDOW));
        assert!(!overlay_style(WS_EX_TOPMOST));
    }
}
