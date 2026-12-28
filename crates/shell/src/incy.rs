//! INCY's own URI performs the action. Smooth never changes proxy settings.
use crate::jobs::{Link,Msg};
use smooth_platform::util;
use std::{path::PathBuf,process::{Command,Stdio},os::windows::process::CommandExt,
 sync::mpsc::{self,SyncSender,RecvTimeoutError},time::{Duration,Instant}};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
const SETTINGS:&str=r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
fn incy_exe()->String {
 let chosen=util::data_dir().join("incy-path.txt");
 std::fs::read_to_string(chosen).ok().map(|p|p.trim().to_owned()).filter(|p|PathBuf::from(p).is_absolute())
 .unwrap_or_else(||format!(r"{}\Programs\INCY\incy.exe",std::env::var("LOCALAPPDATA").unwrap_or_default()))
}
#[derive(Clone,Copy,Debug,PartialEq,Default)]
pub enum Vpn {#[default] Unknown,Off,On,Pending}
impl Vpn{
 pub fn tip(self)->&'static str{match self{
  Self::Off=>"Incy · включить",Self::On=>"Incy · прокси активен · выключить",
  Self::Pending=>"Incy · переключение…",Self::Unknown=>"Incy · статус неизвестен · переключить"
 }}
}
#[link(name="iphlpapi")]
unsafe extern "system" {
 fn GetExtendedTcpTable(data:*mut u32,size:*mut u32,sort:i32,family:u32,kind:u32,reserved:u32)->u32;
}
fn listening(port:u16)->Option<bool>{
 // IPv4 TCP_TABLE_OWNER_PID_LISTENER, six DWORDs per row.
 let mut size=4096u32;
 for _ in 0..3{
  if size>16*1024*1024{return None}
  let mut buf=vec![0u32;(size as usize).div_ceil(4)];
  match unsafe{GetExtendedTcpTable(buf.as_mut_ptr(),&mut size,0,2,3,0)}{
   122=>continue,0=>{},_=>return None,
  }
  let mut unknown=false;
  for row in buf[1..].chunks_exact(6).take(buf[0] as usize){
   if u16::from_be(row[2] as u16)!=port || !matches!(row[1],0|0x0100007f){continue}
   match util::process_path(row[5]){
    Some(path) if path.eq_ignore_ascii_case(&incy_exe()) || path.eq_ignore_ascii_case(&PathBuf::from(incy_exe()).with_file_name("app").join(r"resources\bin\incy-worker.exe").to_string_lossy())=>return Some(true),
    _=>unknown=true,
   }
  }
  return (!unknown).then_some(false)
 }
 None
}
fn matches_proxy(server:&str,port:u16)->bool{
 server.split(';').any(|entry|{
  let addr=entry.rsplit('=').next().unwrap_or("").trim();
  addr==format!("127.0.0.1:{port}")||addr.eq_ignore_ascii_case(&format!("localhost:{port}"))
 })
}
fn status(port:u16)->Vpn{
 let Some(enabled)=util::reg_u32(HKEY_CURRENT_USER,SETTINGS,"ProxyEnable") else{return Vpn::Unknown};
 let active=enabled==1 && util::reg_text(HKEY_CURRENT_USER,SETTINGS,"ProxyServer").is_some_and(|s|matches_proxy(&s,port));
 match (active,listening(port)){
  (true,Some(true))=>Vpn::On,(false,Some(false))=>Vpn::Off,_=>Vpn::Unknown,
 }
}
use windows::Win32::{Foundation::{HWND,LPARAM},UI::WindowsAndMessaging::*};
use smooth_platform::wins;
fn main_frame(h:HWND)->bool{
 let mut name=[0u16;64];
 unsafe{
  if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool(){return false}
  let n=GetClassNameW(h,&mut name);
  String::from_utf16_lossy(&name[..n as usize])=="SunAwtFrame"
   && util::process_path(wins::pid(h)).is_some_and(|p|p.eq_ignore_ascii_case(&incy_exe()))
 }
}
unsafe extern "system" fn check_open(h:HWND,param:LPARAM)->windows::core::BOOL{
 if main_frame(h){unsafe{*(param.0 as *mut bool)=true;}}
 true.into()
}
fn already_open()->bool{
 let mut visible=false;
 let ok=unsafe{EnumWindows(Some(check_open),LPARAM(&mut visible as *mut bool as isize))};
 visible || ok.is_err()
}
fn minimize_if_raised(){
 let h=util::hwnd(wins::foreground());
 if main_frame(h){unsafe{let _=ShowWindowAsync(h,SW_MINIMIZE);}}
}


fn toggle()->bool{
 Command::new(incy_exe()).arg("incy://toggle").creation_flags(0x08000000)
 .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
}
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
static HALO: AtomicBool = AtomicBool::new(false);
static VPN: AtomicBool = AtomicBool::new(false);

pub fn available() -> bool {
    smooth_core::module("incy.enabled") || PathBuf::from(incy_exe()).is_file()
}
pub fn configure(bar: &smooth_core::config::Bar) {
    HALO.store(bar.show_halo, Relaxed);
    VPN.store(bar.show_incy, Relaxed);
}

pub fn start(link:Link)->SyncSender<bool>{
 let battery=link.clone();
 util::thread("halo",move||{
 let mut last=vec![];
 loop{let cells=if HALO.load(Relaxed) { crate::devices::cells() } else { vec![] };if cells!=last{last=cells.clone();battery.send(Msg::Halo(cells));}
 std::thread::sleep(Duration::from_secs(8));}
 });
 let (tx,rx)=mpsc::sync_channel(1);
 if !available() { return tx; }
 util::thread("incy-status",move ||{
  let prefs=PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(r"AppData\Roaming\incy\preferences.json");
  let mut stamp=None;
  let mut port=None;
  let mut last=None;
  let mut pending=None;
  let mut guard_seconds=5;
  let mut guard:Option<Instant>=None;
  loop{
   if !VPN.load(Relaxed) {
    pending=None;
    guard=None;
    std::thread::sleep(Duration::from_millis(500));
    continue;
   }
   let modified=std::fs::metadata(&prefs).ok().and_then(|m|m.modified().ok());
   if modified!=stamp||stamp.is_none(){
    stamp=modified;
    port=std::fs::read(&prefs).ok().and_then(|b|serde_json::from_slice::<serde_json::Value>(&b).ok())
     .and_then(|v|if v["tunnelMode"]=="SYSTEM_PROXY"{u16::try_from(v["socksPort"].as_u64()?).ok()}else{None});
   }
   let now=port.map(status).unwrap_or(Vpn::Unknown);
   let mut wait=2000;
   if let Some(t)=guard{
    if t.elapsed()<Duration::from_secs(guard_seconds){minimize_if_raised();wait=120;}else{guard=None;}
   }
   if let Some((old,since))=pending{
    let elapsed=Instant::now().duration_since(since);
    if elapsed>=Duration::from_millis(850)&&now!=old&&now!=Vpn::Unknown {
     pending=None;last=Some(now);link.send(Msg::Vpn(now,None));
    }else if elapsed.as_secs()>=14 {
     pending=None;last=Some(now);link.send(Msg::Vpn(now,Some("Не удалось подтвердить переключение")));
    }else{wait=wait.min(350)}
   }else if last!=Some(now){last=Some(now);link.send(Msg::Vpn(now,None));}
   match rx.recv_timeout(Duration::from_millis(wait)){
    Err(RecvTimeoutError::Disconnected)=>break,
    Err(RecvTimeoutError::Timeout)=>{},
    Ok(false)=>{guard_seconds=16;guard=Some(Instant::now());},
    Ok(true) if pending.is_none()=>{
     let visible=already_open();
     if toggle(){if !visible{guard_seconds=5;guard=Some(Instant::now());}pending=Some((now,Instant::now()));}
     else{link.send(Msg::Vpn(now,Some("Не удалось запустить Incy")));}
    }
    _=>{}
   }
  }
 });
 tx
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn proxy(){assert!(matches_proxy("http=127.0.0.1:10808;https=localhost:10808",10808));assert!(!matches_proxy("127.0.0.1:108080",10808));assert!(!matches_proxy("192.0.2.1:10808",10808));}
}
