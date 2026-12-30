// Everything 1.4 Unicode IPC, QUERYW / LISTW. Each search runs on its own
// Smooth worker, with an independent message-only window and bounded wait.
use super::files::Hit;
use std::{cell::RefCell, sync::OnceLock, time::{Duration,Instant}};
use windows::{core::*,Win32::{Foundation::*,System::{DataExchange::COPYDATASTRUCT,LibraryLoader::GetModuleHandleW},UI::WindowsAndMessaging::*}};
const COOKIE:usize=0x534D4F4F;
const MATCH_PATH:u32=0x0000_0004;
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
fn query(target:HWND,q:&str,flags:u32)->Option<Vec<Hit>>{
    unsafe {
        static READY:OnceLock<bool>=OnceLock::new();
        let hi=GetModuleHandleW(None).ok()?.into();
        if !*READY.get_or_init(|| RegisterClassW(&WNDCLASSW{lpfnWndProc:Some(receive),hInstance:hi,lpszClassName:CLASS,..Default::default()})!=0){return None}
        let reply=Reply(CreateWindowExW(Default::default(),CLASS,None,Default::default(),0,0,0,0,Some(HWND_MESSAGE),None,Some(hi),None).ok()?);
        RESPONSE.with(|r|r.take());
        let header=[reply.0.0 as u32,COOKIE as u32,flags,0,256];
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
fn split_tokens(q:&str)->(bool,Vec<&str>){
    let q=q.trim();
    let has_sep=q.contains(['/','\\']);
    let tokens:Vec<&str>=if has_sep {
        q.split(['/','\\']).map(str::trim).filter(|s|!s.is_empty()).collect()
    } else {
        q.split_whitespace().filter(|s|!s.is_empty()).collect()
    };
    (has_sep,tokens)
}
fn path_leaf_query(tokens:&[&str])->Option<String>{
    if tokens.len()<2 {return None}
    let quote=|s:&str|{
        let clean=s.replace('"',"");
        if clean.contains(' ') {format!("\"{clean}\"")} else {clean}
    };
    let mut parts:Vec<String>=tokens[..tokens.len()-1].iter().map(|t|format!("path:{}",quote(t))).collect();
    parts.push(quote(tokens[tokens.len()-1]));
    Some(parts.join(" "))
}
fn merge_hits(dst:&mut Vec<Hit>,more:Vec<Hit>){
    for h in more {
        if !dst.iter().any(|x|x.path.eq_ignore_ascii_case(&h.path)) {
            dst.push(h);
        }
    }
}
fn ordered_in_path(path_low:&str,tokens:&[String])->bool{
    let mut pos=0;
    for t in tokens {
        let Some(found)=path_low[pos..].find(t.as_str()) else {return false};
        pos+=found+t.len();
    }
    true
}
fn rank(hits:&mut Vec<Hit>,q:&str,max:usize){
    let (has_sep,raw_tokens)=split_tokens(q);
    let tokens:Vec<String>=raw_tokens.into_iter().map(|s|s.to_lowercase()).collect();
    let leaf=tokens.last().map(|s|s.as_str()).unwrap_or("");
    let norm_path=q.trim().replace('/',"\\").trim_end_matches('\\').to_lowercase();
    hits.sort_by_cached_key(|h|{
        let n=h.name.to_lowercase();
        let p=h.path.to_lowercase();
        let ends_path=has_sep && !norm_path.is_empty() && (p.ends_with(&norm_path) || p==norm_path);
        let in_order=tokens.len()<=1 || ordered_in_path(&p,&tokens);
        (!ends_path,!in_order,n!=leaf,!n.starts_with(leaf),!h.folder,p.matches('\\').count(),n.len(),p.len())
    });
    hits.truncate(max)
}
pub fn running() -> bool {
    unsafe { FindWindowW(w!("EVERYTHING_TASKBAR_NOTIFICATION"), None).is_ok() }
}
pub fn search(q:&str,max:usize)->Option<Vec<Hit>>{
    let q=q.trim();
    if q.is_empty() || q.len()>512 || q.contains('\0'){return None}
    let target=unsafe{FindWindowW(w!("EVERYTHING_TASKBAR_NOTIFICATION"),None)}.ok()?;
    let (has_sep,tokens)=split_tokens(q);
    let norm=q.replace('/',"\\");
    let norm_trim=norm.trim_end_matches('\\');
    let mut hits=Vec::new();
    if has_sep {
        if let Some(pq)=path_leaf_query(&tokens){
            if let Some(more)=query(target,&pq,0){merge_hits(&mut hits,more);}
        }
        if hits.is_empty() && !norm_trim.is_empty() {
            if let Some(more)=query(target,norm_trim,MATCH_PATH){merge_hits(&mut hits,more);}
        }
        if hits.is_empty() && tokens.len()>=2 {
            if let Some(more)=query(target,&tokens.join(" "),MATCH_PATH){merge_hits(&mut hits,more);}
        }
    } else if tokens.len()>=2 {
        if let Some(more)=query(target,q,0){merge_hits(&mut hits,more);}
        if hits.len()<max {
            if let Some(pq)=path_leaf_query(&tokens){
                if let Some(more)=query(target,&pq,0){merge_hits(&mut hits,more);}
            }
        }
        if hits.is_empty() {
            if let Some(more)=query(target,q,MATCH_PATH){merge_hits(&mut hits,more);}
        }
    } else {
        if let Some(more)=query(target,q,0){merge_hits(&mut hits,more);}
        if hits.is_empty() {
            if let Some(more)=query(target,q,MATCH_PATH){merge_hits(&mut hits,more);}
        }
    }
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
    #[test] fn path_queries_and_ranking(){
        assert_eq!(path_leaf_query(&split_tokens("steamapp common").1).as_deref(),Some("path:steamapp common"));
        assert_eq!(path_leaf_query(&split_tokens("steamapps/common").1).as_deref(),Some("path:steamapps common"));
        assert_eq!(path_leaf_query(&split_tokens("Program Files/Steam/common").1).as_deref(),Some("path:\"Program Files\" path:Steam common"));
        for q in ["steamapp common","steamapps/common","steamapps\\common"] {
            let mut hits=vec![
                Hit{name:"common.dll".into(),path:r"D:\SteamLibrary\steamapps\common\Game\common.dll".into(),folder:false},
                Hit{name:"common".into(),path:r"C:\Other\common".into(),folder:true},
                Hit{name:"common".into(),path:r"D:\SteamLibrary\steamapps\common".into(),folder:true},
            ];
            rank(&mut hits,q,8);
            assert_eq!(hits[0].path,r"D:\SteamLibrary\steamapps\common","query={q}");
        }
    }
    #[test]
    #[ignore]
    fn live_everything_partial_path(){
        for q in ["steamapp common","steamapps/common","steamapps\\common"] {
            let hits=search(q,8).unwrap_or_default();
            println!("LIVE {q:?} -> {:?}",hits.iter().map(|h|(&h.path,h.folder)).collect::<Vec<_>>());
            assert!(hits.iter().any(|h|h.folder && h.path.to_lowercase().ends_with(r"steamapps\common")),"missing steamapps\\common for {q:?}: {hits:?}");
        }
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
            assert_eq!(query(win.0,"steamapp",0).unwrap()[0].path,r"D:\Games\Steam\steamapps");
            assert!(query(win.0,"other",0).is_none());
        }
    }
}
