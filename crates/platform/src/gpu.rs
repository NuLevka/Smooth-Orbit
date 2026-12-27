// Optional NVIDIA telemetry. Load only the system driver; no subprocess per tick.
use std::sync::OnceLock;
use windows::{core::*,Win32::System::LibraryLoader::*};
type Read = unsafe extern "C" fn(usize,*mut Util)->i32;
#[repr(C)] #[derive(Default)] struct Util { gpu:u32, memory:u32 }
struct Nv { device:usize, read:Read, name:String }
static NV:OnceLock<Option<Nv>>=OnceLock::new();
pub fn name() -> Option<&'static str> { Some(NV.get()?.as_ref()?.name.as_str()) }
fn connect()->Option<Nv> {
    unsafe {
        let lib=LoadLibraryExW(w!("nvml.dll"),None,LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let init:unsafe extern "C" fn()->i32=std::mem::transmute(GetProcAddress(lib,s!("nvmlInit_v2"))?);
        let get:unsafe extern "C" fn(u32,*mut usize)->i32=std::mem::transmute(GetProcAddress(lib,s!("nvmlDeviceGetHandleByIndex_v2"))?);
        let read:Read=std::mem::transmute(GetProcAddress(lib,s!("nvmlDeviceGetUtilizationRates"))?);
        let mut device=0;
        if init()!=0 || get(0,&mut device)!=0 || device==0 {return None}
        let mut buf=[0u8;96];
        let name=GetProcAddress(lib,s!("nvmlDeviceGetName")).and_then(|ptr| {
            let get_name:unsafe extern "C" fn(usize,*mut u8,u32)->i32=std::mem::transmute(ptr);
            if get_name(device,buf.as_mut_ptr(),buf.len() as u32)!=0 {return None}
            Some(std::ffi::CStr::from_bytes_until_nul(&buf).ok()?.to_string_lossy().into_owned())
        }).unwrap_or_else(||"NVIDIA GPU".into());
        Some(Nv{device,read,name})
    }
}
pub fn usage()->Option<u32> {

    let nv=NV.get_or_init(connect).as_ref()?;
    let mut util=Util::default();
    (unsafe{(nv.read)(nv.device,&mut util)}==0 && util.gpu<=100).then_some(util.gpu)
}
#[cfg(test)]
#[test] fn live_gpu(){
    let v=usage(); println!("NVML GPU: {v:?}");
    assert!(v.is_none_or(|x|x<=100));
}

#[repr(C)]
#[derive(Clone,Copy,Default)]
struct Sample { pid:u32, time:u64, sm:u32, mem:u32, enc:u32, dec:u32 }

// NVML only reports recent active PIDs. Keep the latest sample per process;
// memory bandwidth is not GPU execution time.
pub(crate) fn process_loads()->Option<crate::engines::Loads>{
    let nv=NV.get_or_init(connect).as_ref()?;
    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_micros() as u64;
    let mut list=vec![Sample::default();512];
    let mut n=list.len() as u32;
    let status=unsafe{
        let lib=GetModuleHandleW(w!("nvml.dll")).ok()?;
        let read:unsafe extern "C" fn(usize,*mut Sample,*mut u32,u64)->i32=
            std::mem::transmute(GetProcAddress(lib,s!("nvmlDeviceGetProcessUtilization"))?);
        read(nv.device,list.as_mut_ptr(),&mut n,now.saturating_sub(1_600_000))
    };
    if status==6 {return Some(Default::default())}
    if status!=0 || n>512{return None}
    let mut latest=std::collections::HashMap::<u32,Sample>::new();
    for &s in &list[..n as usize]{
        if s.pid!=0 && s.time>latest.entry(s.pid).or_default().time{latest.insert(s.pid,s);}
    }
    let mut out=crate::engines::Loads::new();
    for (pid,s) in latest{
        for (engine,v) in [("SM",s.sm),("Encode",s.enc),("Decode",s.dec)]{
            if (1..=100).contains(&v){out.entry(pid).or_default().push((engine.to_string(),v as f32/100.0));}
        }
    }
    Some(out)
}
