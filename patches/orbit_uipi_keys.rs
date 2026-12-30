//! Elevated UIPI hotkey bridge for Smooth Orbit.
//!
//! When Orbit Task Manager runs with Administrator privileges, Windows UIPI blocks
//! Medium-integrity `smooth.exe`'s low-level keyboard hook while an elevated window
//! has focus. This module only activates inside an elevated process, only intercepts
//! keys while the foreground window is elevated, and strictly follows the live bitmask
//! published on `SmoothShellHost`'s `GWLP_USERDATA`.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Once;

const MASK_WIN: usize = 1 << 0;
const MASK_ALT_TAB: usize = 1 << 1;
const MASK_CLIPS: usize = 1 << 2;
const MASK_NOTES: usize = 1 << 3;
const MASK_OCR: usize = 1 << 4;
const MASK_TOPMOST: usize = 1 << 5;
const MASK_EXPLORER: usize = 1 << 6;
const MASK_TASKMGR: usize = 1 << 7;
const MASK_VOLUME: usize = 1 << 8;
const MASK_SWITCHING: usize = 1 << 9;

const CODE_WIN: u32 = 1;
const CODE_EXPLORER: u32 = 2;
const CODE_TASKMGR: u32 = 3;
const CODE_CLIPS: u32 = 4;
const CODE_PASTE_PLAIN: u32 = 5;
const CODE_QUICK: u32 = 6;
const CODE_TRAY: u32 = 7;
const CODE_NOTIFICATIONS: u32 = 8;
const CODE_SEARCH: u32 = 9;
const CODE_OCR: u32 = 10;
const CODE_TOPMOST: u32 = 11;
const CODE_SOUND: u32 = 12;
const CODE_APP: u32 = 13;
const CODE_SWITCH: u32 = 14;
const CODE_SWITCH_DONE: u32 = 15;
const CODE_SWITCH_KEY: u32 = 16;
const CODE_VOLUME_UP: u32 = 17;
const CODE_VOLUME_DOWN: u32 = 18;
const CODE_MUTE: u32 = 19;

const VK_TAB: u16 = 0x09;
const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_ESCAPE: u16 = 0x1B;
const VK_LWIN: u16 = 0x5B;
const VK_RWIN: u16 = 0x5C;
const VK_LSHIFT: u16 = 0xA0;
const VK_RSHIFT: u16 = 0xA1;
const VK_LCONTROL: u16 = 0xA2;
const VK_RCONTROL: u16 = 0xA3;
const VK_LMENU: u16 = 0xA4;
const VK_RMENU: u16 = 0xA5;
const VK_VOLUME_MUTE: u16 = 0xAD;
const VK_VOLUME_DOWN: u16 = 0xAE;
const VK_VOLUME_UP: u16 = 0xAF;
const VK_MASK_DUMMY: u16 = 0xE8;

const WH_KEYBOARD_LL: i32 = 13;
const HC_ACTION: i32 = 0;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;
const LLKHF_INJECTED: u32 = 0x10;
const INPUT_KEYBOARD: u32 = 1;
const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const GWLP_USERDATA: i32 = -21;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_ELEVATION_CLASS: u32 = 20;

const OURS: usize = 0x534D_4F50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BridgeCmd {
    code: u32,
    arg: isize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Verdict {
    swallow: bool,
    mask: bool,
    cmd: Option<BridgeCmd>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Held {
    win: bool,
    alt: bool,
    shift: bool,
    ctrl: bool,
}

#[derive(Debug)]
struct UipiMachine {
    win: bool,
    used: bool,
    kept: bool,
    with: bool,
    alt: bool,
    shift: bool,
    alt_kept: bool,
    down: [bool; 256],
    eaten: [bool; 256],
}

impl Default for UipiMachine {
    fn default() -> Self {
        Self {
            win: false,
            used: false,
            kept: false,
            with: false,
            alt: false,
            shift: false,
            alt_kept: false,
            down: [false; 256],
            eaten: [false; 256],
        }
    }
}

impl UipiMachine {
    fn agree(&mut self, vk: u16, held: Held) {
        if self.win && !held.win && !matches!(vk, VK_LWIN | VK_RWIN) {
            self.win = false;
            self.used = false;
            self.kept = false;
            self.with = false;
            self.down[VK_LWIN as usize] = false;
            self.down[VK_RWIN as usize] = false;
        }
        if self.alt && !held.alt && !matches!(vk, VK_LMENU | VK_RMENU | VK_MENU) {
            self.alt = false;
            self.alt_kept = false;
            self.down[VK_LMENU as usize] = false;
            self.down[VK_RMENU as usize] = false;
        }
        if self.shift && !held.shift && !matches!(vk, VK_LSHIFT | VK_RSHIFT | VK_SHIFT) {
            self.shift = false;
            self.down[VK_LSHIFT as usize] = false;
            self.down[VK_RSHIFT as usize] = false;
        }
        let ctrl_down = self.down[VK_LCONTROL as usize] || self.down[VK_RCONTROL as usize];
        if ctrl_down && !held.ctrl && !matches!(vk, VK_LCONTROL | VK_RCONTROL | VK_CONTROL) {
            self.down[VK_LCONTROL as usize] = false;
            self.down[VK_RCONTROL as usize] = false;
        }
    }

    fn step(&mut self, vk: u16, down: bool, mask: usize) -> Verdict {
        let i = vk as usize;
        if i >= 256 {
            return Verdict::default();
        }
        let was = self.down[i];
        self.down[i] = down;

        if !down && self.eaten[i] {
            self.eaten[i] = false;
            return Verdict { swallow: true, mask: false, cmd: None };
        }

        let out = self.inner(vk, down, was, mask);
        if down && out.swallow {
            self.eaten[i] = true;
        }
        out
    }

    fn inner(&mut self, vk: u16, down: bool, was: bool, mask: usize) -> Verdict {
        let win_on = mask & MASK_WIN != 0;
        let alt_tab_on = mask & MASK_ALT_TAB != 0;
        let clips_on = mask & MASK_CLIPS != 0;
        let notes_on = mask & MASK_NOTES != 0;
        let ocr_on = mask & MASK_OCR != 0;
        let topmost_on = mask & MASK_TOPMOST != 0;
        let explorer_on = mask & MASK_EXPLORER != 0;
        let taskmgr_on = mask & MASK_TASKMGR != 0;
        let volume_on = mask & MASK_VOLUME != 0;
        let switching = mask & MASK_SWITCHING != 0;

        let ctrl = self.down[VK_LCONTROL as usize] || self.down[VK_RCONTROL as usize];

        match vk {
            VK_LWIN | VK_RWIN => {
                if down {
                    if !was {
                        self.win = true;
                        self.used = false;
                        self.kept = false;
                        self.with = self.alt || self.shift || ctrl;
                    }
                    return Verdict::default();
                }
                let fire_win = self.win && !self.used && !self.kept && !self.with && win_on;
                let need_mask = (self.win && self.kept) || fire_win;
                self.win = false;
                self.used = false;
                self.kept = false;
                self.with = false;
                return Verdict {
                    swallow: false,
                    mask: need_mask,
                    cmd: fire_win.then_some(BridgeCmd { code: CODE_WIN, arg: 0 }),
                };
            }
            VK_LMENU | VK_RMENU | VK_MENU => {
                self.alt = down;
                if down {
                    self.with |= self.win;
                    self.used |= self.win;
                    return Verdict::default();
                }
                let had_kept = self.alt_kept;
                self.alt_kept = false;
                if switching {
                    return Verdict {
                        swallow: false,
                        mask: had_kept,
                        cmd: Some(BridgeCmd { code: CODE_SWITCH_DONE, arg: 0 }),
                    };
                }
                return Verdict { swallow: false, mask: had_kept, cmd: None };
            }
            VK_LSHIFT | VK_RSHIFT | VK_SHIFT => {
                self.shift = down;
                self.with |= self.win && down;
                return Verdict::default();
            }
            VK_LCONTROL | VK_RCONTROL | VK_CONTROL => {
                self.with |= self.win && down;
                self.used |= self.win && down;
                return Verdict::default();
            }
            _ => {}
        }

        let plain = !self.win && !self.alt && !self.shift && !ctrl;
        if volume_on && plain {
            let code = match vk {
                VK_VOLUME_UP => Some(CODE_VOLUME_UP),
                VK_VOLUME_DOWN => Some(CODE_VOLUME_DOWN),
                VK_VOLUME_MUTE => Some(CODE_MUTE),
                _ => None,
            };
            if let Some(c) = code {
                let fire = down && !(was && c == CODE_MUTE);
                return Verdict { swallow: true, mask: false, cmd: fire.then_some(BridgeCmd { code: c, arg: 0 }) };
            }
        }

        if vk == VK_TAB && self.alt && !self.win && alt_tab_on {
            self.alt_kept = true;
            let back = if self.shift { 1 } else { 0 };
            return Verdict {
                swallow: true,
                mask: false,
                cmd: down.then_some(BridgeCmd { code: CODE_SWITCH, arg: back }),
            };
        }

        if taskmgr_on && vk == VK_ESCAPE && !self.win && !self.alt && self.shift && ctrl {
            return Verdict {
                swallow: true,
                mask: false,
                cmd: (down && !was).then_some(BridgeCmd { code: CODE_TASKMGR, arg: 0 }),
            };
        }
        if win_on && vk == VK_ESCAPE && !self.win && !self.alt && !self.shift && ctrl {
            return Verdict {
                swallow: true,
                mask: false,
                cmd: (down && !was).then_some(BridgeCmd { code: CODE_WIN, arg: 0 }),
            };
        }
        if switching && self.alt {
            self.alt_kept = true;
            return Verdict {
                swallow: true,
                mask: false,
                cmd: down.then_some(BridgeCmd { code: CODE_SWITCH_KEY, arg: vk as isize }),
            };
        }

        if self.win {
            if !self.alt && ctrl && !self.shift && vk == 0x56 && win_on {
                self.kept = true;
                return Verdict { swallow: true, mask: down && !was, cmd: (down && !was).then_some(BridgeCmd { code: CODE_SOUND, arg: 0 }) };
            }
            if !self.alt && ctrl && !self.shift && vk == 0x54 && topmost_on {
                self.kept = true;
                return Verdict { swallow: true, mask: down && !was, cmd: (down && !was).then_some(BridgeCmd { code: CODE_TOPMOST, arg: 0 }) };
            }
            if !self.alt && !ctrl && self.shift && vk == 0x54 && ocr_on {
                self.kept = true;
                return Verdict { swallow: true, mask: false, cmd: (down && !was).then_some(BridgeCmd { code: CODE_OCR, arg: 0 }) };
            }
            if !self.alt && !ctrl && self.shift && vk == 0x56 && clips_on {
                self.kept = true;
                return Verdict { swallow: true, mask: false, cmd: (down && !was).then_some(BridgeCmd { code: CODE_PASTE_PLAIN, arg: 0 }) };
            }
            if !self.alt && !ctrl {
                let cmd = match vk {
                    0x56 if clips_on && !self.shift => Some(BridgeCmd { code: CODE_CLIPS, arg: 0 }),
                    0x45 if explorer_on && !self.shift => Some(BridgeCmd { code: CODE_EXPLORER, arg: 0 }),
                    _ if !win_on => None,
                    0x31..=0x39 => Some(BridgeCmd {
                        code: CODE_APP,
                        arg: ((vk - 0x31) as isize) | ((self.shift as isize) << 8),
                    }),
                    0x41 if !self.shift => Some(BridgeCmd { code: CODE_QUICK, arg: 0 }),
                    0x42 if !self.shift => Some(BridgeCmd { code: CODE_TRAY, arg: 0 }),
                    0x4E if notes_on && !self.shift => Some(BridgeCmd { code: CODE_NOTIFICATIONS, arg: 0 }),
                    0x53 | 0x51 if !self.shift => Some(BridgeCmd { code: CODE_SEARCH, arg: 0 }),
                    _ => None,
                };
                if let Some(c) = cmd {
                    self.kept = true;
                    return Verdict { swallow: true, mask: false, cmd: (down && !was).then_some(c) };
                }
            }
            if down {
                self.used = true;
            }
        }
        Verdict::default()
    }
}

#[repr(C)]
struct KBDLLHOOKSTRUCT {
    vkCode: u32,
    scanCode: u32,
    flags: u32,
    time: u32,
    dwExtraInfo: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KEYBDINPUT {
    wVk: u16,
    wScan: u16,
    dwFlags: u32,
    time: u32,
    dwExtraInfo: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MOUSEINPUT {
    dx: i32,
    dy: i32,
    mouseData: u32,
    dwFlags: u32,
    time: u32,
    dwExtraInfo: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
union INPUT_UNION {
    mi: MOUSEINPUT,
    ki: KEYBDINPUT,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct INPUT {
    r#type: u32,
    u: INPUT_UNION,
}

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MSG {
    hwnd: *mut c_void,
    message: u32,
    wParam: usize,
    lParam: isize,
    time: u32,
    pt: POINT,
}

type HookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowsHookExW(idHook: i32, lpfn: HookProc, hmod: *mut c_void, dwThreadId: u32) -> *mut c_void;
    fn CallNextHookEx(hhk: *mut c_void, nCode: i32, wParam: usize, lParam: isize) -> isize;
    fn UnhookWindowsHookEx(hhk: *mut c_void) -> i32;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: *mut c_void, wMsgFilterMin: u32, wMsgFilterMax: u32) -> i32;
    fn GetForegroundWindow() -> *mut c_void;
    fn GetWindowThreadProcessId(hWnd: *mut c_void, lpdwProcessId: *mut u32) -> u32;
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> *mut c_void;
    fn GetWindowLongPtrW(hWnd: *mut c_void, nIndex: i32) -> isize;
    fn RegisterWindowMessageW(lpString: *const u16) -> u32;
    fn PostMessageW(hWnd: *mut c_void, Msg: u32, wParam: usize, lParam: isize) -> i32;
    fn AllowSetForegroundWindow(dwProcessId: u32) -> i32;
    fn SendInput(cInputs: u32, pInputs: *const INPUT, cbSize: i32) -> u32;
    fn GetAsyncKeyState(vKey: i32) -> i16;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> *mut c_void;
    fn CloseHandle(hObject: *mut c_void) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(ProcessHandle: *mut c_void, DesiredAccess: u32, TokenHandle: *mut *mut c_void) -> i32;
    fn GetTokenInformation(
        TokenHandle: *mut c_void,
        TokenInformationClass: u32,
        TokenInformation: *mut c_void,
        TokenInformationLength: u32,
        ReturnLength: *mut u32,
    ) -> i32;
}

static STARTED: Once = Once::new();
static KEY_MSG: AtomicU32 = AtomicU32::new(0);

struct BridgeState {
    machine: UipiMachine,
    last_fg: isize,
    last_fg_elevated: bool,
}

impl Default for BridgeState {
    fn default() -> Self {
        Self {
            machine: UipiMachine::default(),
            last_fg: 0,
            last_fg_elevated: false,
        }
    }
}

thread_local! {
    static STATE: RefCell<BridgeState> = RefCell::new(BridgeState::default());
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_token_elevated(proc_handle: *mut c_void) -> bool {
    if proc_handle.is_null() {
        return false;
    }
    unsafe {
        let mut token: *mut c_void = std::ptr::null_mut();
        if OpenProcessToken(proc_handle, TOKEN_QUERY, &mut token) == 0 || token.is_null() {
            return false;
        }
        let mut elevation: u32 = 0;
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            &mut elevation as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevation != 0
    }
}

fn is_current_process_elevated() -> bool {
    unsafe { is_token_elevated(GetCurrentProcess()) }
}

fn is_hwnd_elevated(hwnd: *mut c_void) -> bool {
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return false;
        }
        let proc_h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc_h.is_null() {
            return false;
        }
        let elevated = is_token_elevated(proc_h);
        CloseHandle(proc_h);
        elevated
    }
}

fn key_input(vk: u16, up: bool, extended: bool) -> INPUT {
    let mut flags = 0u32;
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        u: INPUT_UNION {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OURS,
            },
        },
    }
}

fn send_mask_dummy() {
    let batch = [key_input(VK_MASK_DUMMY, false, false), key_input(VK_MASK_DUMMY, true, false)];
    unsafe {
        SendInput(batch.len() as u32, batch.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

fn held(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: usize, lparam: isize) -> isize {
    if code != HC_ACTION || lparam == 0 {
        return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
    }
    let msg = wparam as u32;
    let down = match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => true,
        WM_KEYUP | WM_SYSKEYUP => false,
        _ => return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam),
    };
    let k = &*(lparam as *const KBDLLHOOKSTRUCT);
    if (k.flags & LLKHF_INJECTED) != 0 || k.dwExtraInfo == OURS {
        return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
    }
    let vk = k.vkCode as u16;

    let (swallow, mask_now, cmd_host) = STATE.with(|cell| {
        let mut st = cell.borrow_mut();

        // Always finish swallowing key-up for a key we swallowed earlier, even if focus changed.
        if !down && (vk as usize) < 256 && st.machine.eaten[vk as usize] {
            st.machine.eaten[vk as usize] = false;
            st.machine.down[vk as usize] = false;
            return (true, false, None);
        }

        let fg = GetForegroundWindow();
        let fg_id = fg as isize;
        let fg_elev = if fg_id == st.last_fg {
            st.last_fg_elevated
        } else {
            let e = is_hwnd_elevated(fg);
            st.last_fg = fg_id;
            st.last_fg_elevated = e;
            e
        };
        if !fg_elev {
            st.machine.agree(vk, Held::default());
            return (false, false, None);
        }

        let host_class = wide_z("SmoothShellHost");
        let host = FindWindowW(host_class.as_ptr(), std::ptr::null());
        if host.is_null() {
            return (false, false, None);
        }
        let mask = GetWindowLongPtrW(host, GWLP_USERDATA) as usize;
        if mask == 0 {
            return (false, false, None);
        }

        st.machine.agree(
            vk,
            Held {
                win: held(VK_LWIN) || held(VK_RWIN),
                alt: held(VK_MENU),
                shift: held(VK_SHIFT),
                ctrl: held(VK_CONTROL),
            },
        );
        let v = st.machine.step(vk, down, mask);
        (v.swallow, v.mask, v.cmd.map(|c| (c, host)))
    });

    if let Some((cmd, host)) = cmd_host {
        let km = KEY_MSG.load(Relaxed);
        if km != 0 {
            let mut smooth_pid: u32 = 0;
            GetWindowThreadProcessId(host, &mut smooth_pid);
            if smooth_pid != 0 {
                AllowSetForegroundWindow(smooth_pid);
            }
            PostMessageW(host, km, cmd.code as usize, cmd.arg);
        }
    }

    if mask_now {
        if !down && matches!(vk, VK_LWIN | VK_RWIN) {
            let batch = [
                key_input(VK_MASK_DUMMY, false, false),
                key_input(VK_MASK_DUMMY, true, false),
                key_input(vk, true, true),
            ];
            if SendInput(batch.len() as u32, batch.as_ptr(), std::mem::size_of::<INPUT>() as i32) == 3 {
                return 1;
            }
        } else {
            send_mask_dummy();
        }
    }

    if swallow {
        return 1;
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub fn start_if_elevated() {
    if !is_current_process_elevated() {
        return;
    }
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("orbit-uipi-keys".into())
            .spawn(|| unsafe {
                let name = wide_z("SmoothOrbitKey");
                KEY_MSG.store(RegisterWindowMessageW(name.as_ptr()), Relaxed);
                let h = SetWindowsHookExW(WH_KEYBOARD_LL, hook_proc, std::ptr::null_mut(), 0);
                if h.is_null() {
                    return;
                }
                let mut m = MSG {
                    hwnd: std::ptr::null_mut(),
                    message: 0,
                    wParam: 0,
                    lParam: 0,
                    time: 0,
                    pt: POINT { x: 0, y: 0 },
                };
                while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {}
                UnhookWindowsHookEx(h);
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(m: &mut UipiMachine, mask: usize, keys: &[(u16, bool)]) -> Vec<Verdict> {
        keys.iter().map(|&(vk, down)| m.step(vk, down, mask)).collect()
    }

    #[test]
    fn win_e_forwards_explorer_and_masks_win_release() {
        let mask = MASK_WIN | MASK_EXPLORER;
        let v = run(&mut UipiMachine::default(), mask, &[
            (VK_LWIN, true),
            (0x45, true),
            (0x45, false),
            (VK_LWIN, false),
        ]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, cmd: Some(BridgeCmd { code: CODE_EXPLORER, arg: 0 }) });
        assert_eq!(v[2], Verdict { swallow: true, mask: false, cmd: None });
        assert_eq!(v[3], Verdict { swallow: false, mask: true, cmd: None });
    }

    #[test]
    fn win_tap_forwards_start_only_when_alone() {
        let mask = MASK_WIN | MASK_EXPLORER;
        let v = run(&mut UipiMachine::default(), mask, &[(VK_LWIN, true), (VK_LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: false, mask: true, cmd: Some(BridgeCmd { code: CODE_WIN, arg: 0 }) });

        // Win+D must pass straight through to Windows.
        let v2 = run(&mut UipiMachine::default(), mask, &[(VK_LWIN, true), (0x44, true), (0x44, false), (VK_LWIN, false)]);
        assert!(v2.iter().all(|x| x.cmd.is_none() && !x.swallow));
    }

    #[test]
    fn ctrl_shift_esc_and_win_v_and_alt_tab_work() {
        let mask = MASK_WIN | MASK_TASKMGR | MASK_CLIPS | MASK_ALT_TAB;
        let v = run(&mut UipiMachine::default(), mask, &[
            (VK_LCONTROL, true),
            (VK_LSHIFT, true),
            (VK_ESCAPE, true),
            (VK_ESCAPE, false),
            (VK_LSHIFT, false),
            (VK_LCONTROL, false),
        ]);
        assert_eq!(v[2].cmd, Some(BridgeCmd { code: CODE_TASKMGR, arg: 0 }));
        assert!(v[2].swallow);

        let v2 = run(&mut UipiMachine::default(), mask, &[(VK_LWIN, true), (0x56, true), (0x56, false), (VK_LWIN, false)]);
        assert_eq!(v2[1].cmd, Some(BridgeCmd { code: CODE_CLIPS, arg: 0 }));

        let v3 = run(&mut UipiMachine::default(), mask, &[(VK_LWIN, true), (0x41, true), (0x41, false), (VK_LWIN, false)]);
        assert_eq!(v3[1].cmd, Some(BridgeCmd { code: CODE_QUICK, arg: 0 }));

        let v4 = run(&mut UipiMachine::default(), mask, &[(VK_LMENU, true), (VK_TAB, true), (VK_TAB, false)]);
        assert_eq!(v4[1].cmd, Some(BridgeCmd { code: CODE_SWITCH, arg: 0 }));
    }

    #[test]
    fn disabled_mask_passes_everything_through() {
        let v = run(&mut UipiMachine::default(), 0, &[
            (VK_LWIN, true),
            (0x45, true),
            (0x45, false),
            (VK_LWIN, false),
        ]);
        assert!(v.iter().all(|x| x.cmd.is_none() && !x.swallow && !x.mask));
    }

    #[test]
    fn win_shift_s_stays_with_windows() {
        let mask = MASK_WIN | MASK_CLIPS | MASK_OCR | MASK_EXPLORER;
        let v = run(&mut UipiMachine::default(), mask, &[
            (VK_LWIN, true),
            (VK_LSHIFT, true),
            (0x53, true),
            (0x53, false),
            (VK_LSHIFT, false),
            (VK_LWIN, false),
        ]);
        assert!(v.iter().all(|x| x.cmd.is_none() && !x.swallow));
    }
}
