// Everything 1.4 Unicode IPC, QUERYW / LISTW. Each search runs on its own
// Smooth worker, with an independent message-only window and bounded wait.
use super::files::Hit;
use std::{cell::RefCell, sync::OnceLock, time::{Duration,Instant}};
use windows::{core::*,Win32::{Foundation::*,System::{DataExchange::COPYDATASTRUCT,LibraryLoader::GetModuleHandleW},UI::WindowsAndMessaging::*}};
const COOKIE:usize=0x534D4F4F;
const CLASS:PCWSTR=w!("Smooth.Everything.Result.1");
thread_local! { static RESPONSE:RefCell<Option<Vec<Hit>>>=const {RefCell::new(None)}; }

fn parse(data:&[u8])->Option<Vec<Hit>>{
    let word=|i:usize| Some(u32::from_le_bytes(data.get(i..i+4)?.try_into().ok()?) as usize);
    let count=word(20)?;
    if count>256 || data.len()<28+count*12 {return None}
    let string=|i:usize| {
        let start=word(i)?;
        if start<28+count*12 {return None}
        let mut v=Vec::new();
        for p in data.get(start..)?.chunks_exact(2).take(32768){
            let ch=u16::from_le_bytes([p[0],p[1]]);
            if ch==0 {return String::from_utf16(&v).ok()}
            v.push(ch);
        }
        None
    };
    let mut hits=vec![];
    for i in 0..count {
        let base=28+i*12;
        let name=string(base+4)?;
        let dir=string(base+8)?;
        let bytes=dir.as_bytes();
        if bytes.len()<2 || !bytes[0].is_ascii_alphabetic() || bytes[1]!=b':' ||
            (bytes.len()>2 && bytes[2]!=b'\\') || name.is_empty() || name.contains(['\\','/',':']) {continue}
        let path=format!("{}\\{}",dir.trim_end_matches('\\'),name);
        hits.push(Hit{name,path,folder:word(base)?&1!=0});
    }
    Some(hits)
}
unsafe extern "system" fn receive(h:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
    if msg==WM_COPYDATA && l.0!=0 {
        let d=&*(l.0 as *const COPYDATASTRUCT);
        if d.dwData==COOKIE && !d.lpData.is_null() && (28..=4_194_304).contains(&d.cbData){
            let data=std::slice::from_raw_parts(d.lpData as *const u8,d.cbData as usize);
            RESPONSE.with(|r|r.replace(parse(data)));
            return LRESULT(1)
        }
    }
    DefWindowProcW(h,msg,w,l)
}
struct Reply(HWND);
impl Drop for Reply {fn drop(&mut self){unsafe{let _=DestroyWindow(self.0);}}}
fn query(target:HWND,q:&str)->Option<Vec<Hit>>{
    unsafe {
        static READY:OnceLock<bool>=OnceLock::new();
        let hi=GetModuleHandleW(None).ok()?.into();
        if !*READY.get_or_init(|| RegisterClassW(&WNDCLASSW{lpfnWndProc:Some(receive),hInstance:hi,lpszClassName:CLASS,..Default::default()})!=0){return None}
        let reply=Reply(CreateWindowExW(Default::default(),CLASS,None,Default::default(),0,0,0,0,Some(HWND_MESSAGE),None,Some(hi),None).ok()?);
        RESPONSE.with(|r|r.take());
        let header=[reply.0.0 as u32,COOKIE as u32,0,0,256];
        let mut buf:Vec<u8>=header.into_iter().flat_map(u32::to_le_bytes).collect();
        buf.extend(q.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        let packet=COPYDATASTRUCT{dwData:2,cbData:buf.len() as u32,lpData:buf.as_mut_ptr().cast()};
        let mut accepted=0;
        let start=Instant::now();
        if SendMessageTimeoutW(target,WM_COPYDATA,WPARAM(reply.0.0 as usize),LPARAM(&packet as *const _ as isize),SMTO_ABORTIFHUNG,250,Some(&mut accepted)).0==0 || accepted==0{return None}
        while start.elapsed()<Duration::from_millis(650){
            let mut msg=MSG::default();
            if PeekMessageW(&mut msg,Some(reply.0),0,0,PM_REMOVE).as_bool(){DispatchMessageW(&msg);}
            if let Some(hits)=RESPONSE.with(|r|r.take()){return Some(hits)}
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }
}
fn rank(hits:&mut Vec<Hit>,q:&str,max:usize){
    let key=q.to_lowercase();
    hits.sort_by_cached_key(|h|{
        let n=h.name.to_lowercase();
        (n!=key,!n.starts_with(&key),!h.folder,n.len(),h.path.len())
    });
    hits.truncate(max)
}
pub fn search(q:&str,max:usize)->Option<Vec<Hit>>{
    if q.is_empty() || q.len()>512 || q.contains('\0'){return None}
    let target=unsafe{FindWindowW(w!("EVERYTHING_TASKBAR_NOTIFICATION"),None)}.ok()?;
    let mut hits=query(target,q)?;
    if hits.is_empty(){return None}
    rank(&mut hits,q,max);
    Some(hits)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn unicode_and_bounds(){
        let mut d=vec![0u8;40]; d[20]=1; d[28]=1; d[32]=40;
        d.extend("Загрузки\0".encode_utf16().flat_map(u16::to_le_bytes));
        d[36]=d.len() as u8;
        d.extend("D:\\Игры\0".encode_utf16().flat_map(u16::to_le_bytes));
        let a=parse(&d).unwrap();assert!(a[0].folder);assert_eq!(a[0].path,r"D:\Игры\Загрузки");
        d.pop();assert!(parse(&d).is_none());d[32]=255;assert!(parse(&d).is_none());
    }
    #[test] fn steam(){
        let mut a=vec!["steamapp.exe","mysteamapp","steamapps"].into_iter().map(|n|Hit{name:n.into(),path:n.into(),folder:n=="steamapps"}).collect();
        rank(&mut a,"SteamApp",1);assert_eq!(a[0].name,"steamapps");
    }
}

#[cfg(test)]
mod ipc_tests {
    use super::*;
    unsafe extern "system" fn server(h:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
        if msg!=WM_COPYDATA {return DefWindowProcW(h,msg,w,l)}
        let d=&*(l.0 as *const COPYDATASTRUCT);
        let b=std::slice::from_raw_parts(d.lpData as *const u8,d.cbData as usize);
        let q:Vec<u8>="steamapp\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        if d.dwData!=2 || b.get(20..)!=Some(&q[..]) {return LRESULT(0)}
        let mut a=vec![0u8;40]; a[0]=1;a[8]=1;a[12]=1;a[20]=1;a[28]=1;a[32]=40;
        a.extend("steamapps\0".encode_utf16().flat_map(u16::to_le_bytes));
        a[36]=a.len() as u8;
        a.extend("D:\\Games\\Steam\0".encode_utf16().flat_map(u16::to_le_bytes));
        let result=COPYDATASTRUCT{dwData:u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize,cbData:a.len() as u32,lpData:a.as_mut_ptr().cast()};
        SendMessageW(HWND(w.0 as _),WM_COPYDATA,Some(WPARAM(h.0 as usize)),Some(LPARAM(&result as *const _ as isize)))
    }
    #[test] fn roundtrip(){
        unsafe{
            let hi=GetModuleHandleW(None).unwrap().into();
            let class=w!("Smooth.MockEverything");
            RegisterClassW(&WNDCLASSW{lpfnWndProc:Some(server),hInstance:hi,lpszClassName:class,..Default::default()});
            let win=Reply(CreateWindowExW(Default::default(),class,None,Default::default(),0,0,0,0,Some(HWND_MESSAGE),None,Some(hi),None).unwrap());
            assert_eq!(query(win.0,"steamapp").unwrap()[0].path,r"D:\Games\Steam\steamapps");
            assert!(query(win.0,"other").is_none());
        }
    }
}
