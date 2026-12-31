//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn devices_action(&mut self,k:String){
        if !self.st.cfg.bar.show_incy { return; }
        let d=&mut self.st.devices;
        if d.busy{return}
        self.dirty|=topic::VIEW;
        match k.as_str(){
            "prev"=>{d.page=d.page.saturating_sub(1);return},
            "next"=>{if (d.page+1)*8<d.servers.0.len(){d.page+=1;}return},
            "list"=>d.servers.1="Обновление…".into(),
            "ping"=>d.servers.1="Измеряю время TCP-подключения…".into(),
            _=>{if self.st.vpn==crate::incy::Vpn::Pending{return}
                let _=self.incy.try_send(false);d.servers.1="Переключаю сервер…".into();}
        }
        d.busy=true;
        let link=self.link.clone();
        util::thread("servers",move||{
            use std::{os::windows::process::CommandExt,process::{Command,Stdio}};
            let Some(exe) = crate::modules::battery_exe() else {
                link.send(jobs::Msg::Servers(None));
                return;
            };
            let result=Command::new(exe).arg("--servers").arg(&k)
                .creation_flags(0x08000000).stdin(Stdio::null()).stderr(Stdio::null()).output().ok().and_then(|v|serde_json::from_slice(&v.stdout).ok());
            link.send(jobs::Msg::Servers(result));
        });
    }
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::OrbitTool(action) => {
                use std::os::windows::process::CommandExt;
                let exe = std::env::current_exe().unwrap_or_default().with_file_name("OrbitTools.exe");
                if matches!(action, "install" | "choose" | "unlink-vpn" | "subscription" | "files-default-on" | "files-default-off" | "search-service" | "search-unservice" | "taskmgr-system-on" | "taskmgr-system-off") {
                    let link = self.link.clone();
                    util::thread("orbit-tool", move || {
                        if let Ok(mut child) = std::process::Command::new(exe)
                            .arg(action)
                            .creation_flags(0x08000000)
                            .spawn()
                        {
                            let _ = child.wait();
                            link.send(jobs::Msg::OrbitToolDone(action));
                        } else {
                            link.send(jobs::Msg::OrbitToolDone("error"));
                        }
                    });
                } else if std::process::Command::new(exe).arg(action).creation_flags(0x08000000).spawn().is_err() {
                    self.say("Smooth Orbit", "OrbitTools.exe недоступен");
                }
            }
            Act::RefreshHalo=>{
                if !self.st.cfg.bar.show_halo { return; }
                if self.st.devices.refreshing{return}
                self.st.devices.refreshing=true;
                self.dirty|=topic::VIEW;
                let link=self.link.clone();
                let ttl=crate::devices::ttl_from_minutes(self.st.cfg.bar.halo_timeout_min);
                util::thread("halo-refresh",move||{
                    let sent=crate::devices::request_refresh();
                    if sent{std::thread::sleep(Duration::from_millis(1800));}
                    let mut list=crate::devices::cells_with_ttl(ttl);
                    if sent && list.iter().any(|c|c.asleep){
                        std::thread::sleep(Duration::from_millis(2200));
                        list=crate::devices::cells_with_ttl(ttl);
                    }
                    link.send(jobs::Msg::HaloRefresh(list,sent));
                });
            }
            Act::HaloHide(id)=>{
                self.st.devices.hide(&id);
                self.st.devices.merge_halo(&self.st.tray);
                self.dirty|=topic::VIEW;
            }
            Act::HaloUnhide=>{
                self.st.devices.unhide_all();
                self.st.devices.merge_halo(&self.st.tray);
                self.dirty|=topic::VIEW;
            }
            Act::Devices(k)=>self.devices_action(k),
            Act::Incy => {
                if !self.st.cfg.bar.show_incy { return; }
                if self.st.devices.busy{return}
                if self.st.vpn!=crate::incy::Vpn::Pending {
                    if self.incy.try_send(true).is_ok(){
                        self.st.vpn=crate::incy::Vpn::Pending;
                        self.dirty|=topic::VIEW;
                    }else{self.say("Incy","Команда недоступна");}
                }
            }
            Act::SyncNow => {
                if !self.st.cfg.bar.show_sync { return; }
                if self.st.sync_state == 1 {return}
                self.cancel(Tick::SyncReset);
                self.st.sync_state=1;
                self.dirty |= topic::VIEW;
                let link=self.link.clone();
                let result=std::thread::Builder::new().name("syncthing".into()).spawn(move || {
                    use std::{ffi::OsStr,os::windows::process::CommandExt,process::{Command,Stdio}};
                    let local = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
                    let bundled = util::data_dir().join("Tools").join("syncthing-windows-amd64-v2.2.0").join("syncthing.exe");
                    let syncthing_bin = if bundled.is_file() {
                        bundled.clone()
                    } else {
                        let winget = local.join(r"Microsoft\WinGet\Packages");
                        std::fs::read_dir(&winget)
                            .ok()
                            .into_iter()
                            .flatten()
                            .flatten()
                            .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("syncthing"))
                            .flat_map(|e| {
                                let p = e.path();
                                let mut cands = vec![p.join("syncthing.exe")];
                                if let Ok(sub) = std::fs::read_dir(&p) {
                                    for s in sub.flatten() {
                                        if s.path().is_dir() {
                                            cands.push(s.path().join("syncthing.exe"));
                                        }
                                    }
                                }
                                cands
                            })
                            .find(|p| p.is_file())
                            .unwrap_or_else(|| std::path::PathBuf::from("syncthing.exe"))
                    };
                    let profile = util::data_dir().join("SyncProfile");
                    // Never migrate an existing user's database. For a fresh install,
                    // start the bundled server only on an explicit click; if it is already
                    // running (serve exits non-zero with existing config.xml), open its GUI.
                    let has_external_cfg = local.join(r"Syncthing\config.xml").is_file();
                    let external = has_external_cfg
                        || std::env::var_os("STHOMEDIR").is_some() || std::env::var_os("STCONFDIR").is_some();
                    let run = |bin: &std::path::Path, args: &[&OsStr], wait_secs: u64, keep_running: bool| -> i32 {
                        Command::new(bin).args(args).current_dir(util::data_dir())
                            .creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
                            .spawn().ok().map(|mut child| {
                                let deadline = Instant::now() + Duration::from_secs(wait_secs);
                                loop {
                                    match child.try_wait() {
                                        Ok(Some(status)) => break status.code().unwrap_or(1),
                                        Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
                                        Ok(None) if keep_running => break 0,
                                        _ => { let _ = child.kill(); let _ = child.wait(); break 8; }
                                    }
                                }
                            }).unwrap_or(-1)
                    };
                    let code = if external {
                        let r = run(&syncthing_bin, &[OsStr::new("browser")], 15, false);
                        if r == -1 && has_external_cfg {
                            util::open("http://127.0.0.1:8384/");
                            0
                        } else {
                            r
                        }
                    } else {
                        let serve = run(&bundled, &[
                            OsStr::new("--home"), profile.as_os_str(),
                            OsStr::new("serve"), OsStr::new("--no-upgrade"),
                        ], 3, true);
                        if serve != 0 && serve != -1 && profile.join("config.xml").is_file() {
                            run(&bundled, &[OsStr::new("--home"), profile.as_os_str(), OsStr::new("browser")], 15, false)
                        } else {
                            serve
                        }
                    };
                    link.send(jobs::Msg::SyncDone(code));
                });
                if result.is_err(){ self.st.sync_state=0; self.say(tr("Sync"),"Не удалось запустить проверку"); }
            }
            Act::Parcel(key)=>self.parcel_action(key),
            Act::None | Act::Slide(_) | Act::ResizeMeters => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (matches!(w, What::Start)
                        || (self.st.cfg.bar.floating_panels && panel_owner(&w).is_some())
                        || matches!(w, What::Widget(smooth_core::config::Island::Apps | smooth_core::config::Island::Memory | smooth_core::config::Island::Cpu | smooth_core::config::Island::Gpu | smooth_core::config::Island::Disk | smooth_core::config::Island::Network | smooth_core::config::Island::Halo)))
                        .then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::RestartApp(id)=>{
                let targets:Vec<_>=self.st.wins.iter().filter(|w|self.st.owner.get(&w.hwnd)==Some(&id)).cloned().collect();
                self.close(false);
                if targets.is_empty() || id.starts_with("steam:") || id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER)
                    || self.st.wins.iter().any(|w|self.st.owner.get(&w.hwnd)!=Some(&id)&&targets.iter().any(|t|t.pid==w.pid)){
                    self.say("Restart","Не удалось выделить процесс приложения");return;
                }
                self.expect();
                let link=self.link.clone();
                util::thread("restart-app",move||{
                    let result=wins::stop_for_restart(&targets).and_then(|_|{
                        if apps::launch(&id,false){Ok(())}else{Err("Приложение закрыто, повторный запуск не удался")}
                    });
                    link.send(jobs::Msg::Restarted(id,result));
                });
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.save_timer();
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.save_timer();
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                self.dirty |= topic::NET;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| audio::same_app(&s.exe, &exe)) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::AiDay(d) => {
                self.st.ai_day = d.clamp(-6, 0);
                self.st.ai_more = false;
                self.dirty |= topic::LIMITS;
            }
            Act::AiFilter(s) => {
                self.st.ai_filter = s;
                self.st.ai_more = false;
                self.dirty |= topic::LIMITS;
            }
            Act::AiMore => {
                self.st.ai_more ^= true;
                self.dirty |= topic::LIMITS;
            }
            Act::Url(u) => {
                if u == "orbit-settings:files" {
                    self.expect();
                    self.close(false);
                    util::thread("orbit-files-settings", move || {
                        if let Some(exe) = crate::modules::files_exe() {
                            use std::os::windows::process::CommandExt;
                            if let Ok(child) = std::process::Command::new(&exe)
                                .arg("--settings=overview")
                                .current_dir(exe.parent().unwrap_or_else(|| std::path::Path::new(".")))
                                .creation_flags(0x0800_0000)
                                .spawn()
                            {
                                let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id()) };
                            }
                        }
                    });
                    return;
                }
                if u == "orbit-settings:taskmgr" {
                    self.expect();
                    self.close(false);
                    util::thread("orbit-taskmgr-settings", move || {
                        if let Some(exe) = crate::modules::taskmgr_exe() {
                            use std::os::windows::process::CommandExt;
                            if let Ok(child) = std::process::Command::new(&exe)
                                .args(["--page", "settings"])
                                .current_dir(exe.parent().unwrap_or_else(|| std::path::Path::new(".")))
                                .creation_flags(0x0800_0000)
                                .spawn()
                            {
                                let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id()) };
                            }
                        }
                    });
                    return;
                }
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Peek(p) => {
                if !self.st.cfg.bar.file_preview { return; }
                self.expect();
                if crate::extras::run_with_pref(&p, false, self.st.cfg.bar.preview_prefer_builtin) { self.close(false); } else { self.say("Smooth Orbit", "Не удалось открыть предпросмотр"); }
            }
            Act::PasteFile(p) => {
                if !self.st.cfg.bar.paste_file { return; }
                self.expect();
                if crate::extras::run(&p,true) {self.close(false);} else {self.say("Smooth Orbit", "Не удалось открыть диалог сохранения");}
            }
            Act::Ocr => {
                self.close(false);
                self.start_ocr();
            }
            Act::LaunchOrbit(page) => {
                let cfg = self.st.cfg.clone();
                let accent = self.st.pal.accent.hex();
                self.expect();
                self.close(false);
                util::thread("orbit-launch", move || match page {
                    Page::Files => crate::modules::open_folder_mode(None, &cfg, &accent, true),
                    Page::TaskManager => crate::modules::open_task_manager_mode(&cfg, &accent, true),
                    _ => {}
                });
            }
            Act::OpenTaskManager => {
                self.expect();
                self.close(false);
                let cfg = self.st.cfg.clone();
                let accent_hex = self.st.pal.accent.hex();
                util::thread("taskmgr-open", move || crate::modules::open_task_manager(&cfg, &accent_hex));
            }
            Act::OpenFolder(p) => {
                self.expect();
                self.close(false);
                let cfg = self.st.cfg.clone();
                let accent_hex = self.st.pal.accent.hex();
                util::thread("folder-open", move || {
                    let path = (!p.is_empty()).then(|| std::path::PathBuf::from(&p));
                    crate::modules::open_folder(path.as_deref(), &cfg, &accent_hex);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                let cfg = self.st.cfg.clone();
                let accent_hex = self.st.pal.accent.hex();
                util::thread("open", move || crate::modules::reveal_in_files(&p, &cfg, &accent_hex));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::ClaudeSetup => {
                match crate::install::claude_setup() {
                    Ok(()) => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::AboutTab(t) => {
                self.st.about_tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::HomeTab(t) => {
                self.st.home_settings_tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::SearchTab(t) => {
                self.st.search_settings_tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::ToggleAdvanced(p) => {
                match p {
                    Page::Files => self.st.files_advanced = !self.st.files_advanced,
                    Page::TaskManager => self.st.taskmgr_advanced = !self.st.taskmgr_advanced,
                    _ => {}
                }
                self.dirty |= topic::VIEW;
            }
            Act::InstallPack(pack, target_page) => {
                let Some(repo) = smooth_core::UPDATE_REPO else { return };
                let cur = self.st.packs.get(&pack).cloned().unwrap_or_default();
                if matches!(cur, crate::modules::PackState::Downloading(_) | crate::modules::PackState::Installing | crate::modules::PackState::Removing) {
                    return;
                }
                self.st.packs.insert(pack, crate::modules::PackState::Downloading(0));
                self.dirty |= topic::VIEW;
                let link = self.link.clone();
                let tag = format!("v{}", smooth_core::VERSION);
                util::thread("module-install", move || {
                    crate::modules::install(pack, repo, &tag, target_page, link);
                });
            }
            Act::UninstallPack(pack) => {
                let cur = self.st.packs.get(&pack).cloned().unwrap_or_default();
                if matches!(cur, crate::modules::PackState::Downloading(_) | crate::modules::PackState::Installing | crate::modules::PackState::Removing) {
                    return;
                }
                match pack {
                    crate::modules::ModulePack::Transfer => {
                        crate::receive::enable(false, "");
                    }
                    crate::modules::ModulePack::Battery => {
                        crate::devices::enable_halo(false);
                    }
                    _ => {}
                }
                self.st.packs.insert(pack, crate::modules::PackState::Removing);
                self.dirty |= topic::VIEW;
                let link = self.link.clone();
                util::thread("module-uninstall", move || {
                    crate::modules::uninstall(pack, link);
                });
            }
            Act::ChooseAccent => {
                let initial = self.st.pal.accent;
                let link = self.link.clone();
                util::thread("choose-accent", move || {
                    if let Some(hex) = choose_accent(initial) { link.send(jobs::Msg::Accent(hex)); }
                });
            }
            Act::CheckUpdate => {
                if let Some(repo) = smooth_core::UPDATE_REPO {
                    if !matches!(self.st.update, crate::updater::UpdateState::Checking | crate::updater::UpdateState::Downloading(_, _) | crate::updater::UpdateState::Installing(_)) {
                        self.st.update = crate::updater::UpdateState::Checking;
                        self.dirty |= topic::VIEW;
                        let link = self.link.clone();
                        util::thread("update-check", move || {
                            let res = crate::updater::check(repo, smooth_core::update_asset());
                            link.send(jobs::Msg::UpdateState(res));
                        });
                    }
                }
            }
            Act::ApplyUpdate => {
                if smooth_core::UPDATE_REPO.is_some() {
                    if let crate::updater::UpdateState::Available(info) = self.st.update.clone() {
                        self.st.update = crate::updater::UpdateState::Downloading(info.clone(), 0);
                        self.dirty |= topic::VIEW;
                        let link = self.link.clone();
                        util::thread("update-apply", move || {
                            crate::updater::download_and_install(info, link);
                        });
                    }
                }
            }
            Act::PinIsland(i) => {
                if i == smooth_core::config::Island::Apps {
                    return;
                }
                let coords = self
                    .screen(at.monitor)
                    .and_then(|s| s.island(i).map(|r| ((r.cx() / s.ctx.w.max(1.0)).clamp(0.0, 1.0), (r.cy() / s.ctx.h.max(1.0)).clamp(0.0, 1.0))))
                    .or_else(|| self.st.cfg.bar.positions.get(&i).map(|p| (p.x, p.y)));
                if let Some((nx, ny)) = coords {
                    self.set(|c| {
                        c.bar.positions.insert(i, smooth_core::config::IslandPos { x: nx, y: ny, locked: true });
                    });
                    self.say(tr("Pinned"), tr("Widget is locked at this spot"));
                }
            }
            Act::UnpinIsland(i) => {
                let exists = self.st.cfg.bar.positions.contains_key(&i);
                if exists {
                    self.set(|c| {
                        if let Some(p) = c.bar.positions.get_mut(&i) {
                            p.locked = false;
                        }
                    });
                    self.say(tr("Unlocked"), tr("Widget can be moved again"));
                }
            }
            Act::ResetAllIslands => {
                self.set(|c| {
                    c.bar.positions.clear();
                    let old=std::mem::take(&mut c.bar.order);
                    c.bar.order = smooth_core::config::Bar::default().order;
                    c.bar.order.retain(|i|old.contains(i));
                    for i in old {
                        if !c.bar.order.contains(&i) {c.bar.order.push(i);}
                    }
                });
            }
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.save_timer();
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let x = screen.m.x + (at.x * screen.scale).round() as i32;
            let y = screen.m.y + (at.y * screen.scale).round() as i32;
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Accent => {
                if let Some(hex) = parse_accent(&text) {
                    self.set(|c| c.look.accent = hex);
                    clear(self);
                    self.set_field(None);
                } else { self.say("HEX / RGB", "#FF791A  ·  255, 121, 26"); }
            }
            Field::Name | Field::Font | Field::Github | Field::TransferAlias => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Accent => {
                if !t.is_empty() {
                    if let Some(hex) = parse_accent(&t) {
                        self.set(|c| c.look.accent = hex);
                    }
                }
                self.st.drafts.remove(&Field::Accent);
            }
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::TransferAlias => self.set(|c| c.bar.transfer_alias = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}

fn parse_accent(raw: &str) -> Option<String> {
    let v=raw.trim();
    if let Some(c)=smooth_core::color::Color::parse(v) {return Some(c.hex());}
    let s=v.to_ascii_lowercase();
    let triple=s.strip_prefix("rgb(").and_then(|s|s.strip_suffix(')')).unwrap_or(&s);
    let mut parts=triple.split(',').map(|x|x.trim().parse::<u8>());
    let (r,g,b)=(parts.next()?.ok()?,parts.next()?.ok()?,parts.next()?.ok()?);
    parts.next().is_none().then(||format!("#{r:02x}{g:02x}{b:02x}"))
}

fn choose_accent(c: smooth_core::color::Color) -> Option<String> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Picker {
        size:u32, owner:*mut c_void, instance:*mut c_void, color:u32, custom:*mut u32,
        flags:u32, data:isize, hook:*mut c_void, template:*const u16,
    }
    #[link(name="comdlg32")]
    extern "system" { fn ChooseColorW(p:*mut Picker)->i32; }
    let byte=|x:f32| (255.*x).round() as u32;
    let mut custom=[0xffffffu32;16];
    let mut p: Picker=unsafe{std::mem::zeroed()};
    p.size=std::mem::size_of::<Picker>() as u32;
    p.color=byte(c.r)|(byte(c.g)<<8)|(byte(c.b)<<16);
    p.flags=3;
    p.custom=custom.as_mut_ptr();
    if unsafe{ChooseColorW(&mut p)}==0{return None}
    Some(format!("#{:02x}{:02x}{:02x}",p.color&255,(p.color>>8)&255,(p.color>>16)&255))
}

#[test]
fn accepts_hex_or_rgb_without_silent_clamping(){
    for s in ["#ff791a","FF791A","rgb(255, 121, 26)","255,121,26"]{
        assert_eq!(parse_accent(s).unwrap().to_lowercase(),"#ff791a");
    }
    for s in ["","256,20,0","15,0,-1","ff00","1,2,3,4"]{assert!(parse_accent(s).is_none());}
}
