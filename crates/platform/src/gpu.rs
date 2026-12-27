// Optional GPU telemetry (NVML + WDDM D3DKMT). System DLLs only; no admin or subprocess per tick.
use std::ffi::c_void;
use std::sync::OnceLock;
use windows::{core::*, Win32::System::LibraryLoader::*};

type Read = unsafe extern "C" fn(usize, *mut Util) -> i32;
type ReadTemp = unsafe extern "C" fn(usize, u32, *mut u32) -> i32;
#[repr(C)]
#[derive(Default)]
struct Util { gpu: u32, memory: u32 }
struct Nv { device: usize, read: Read, temp: Option<ReadTemp>, name: String }
static NV: OnceLock<Option<Nv>> = OnceLock::new();

pub fn name() -> Option<&'static str> { Some(NV.get()?.as_ref()?.name.as_str()) }

fn connect() -> Option<Nv> {
    unsafe {
        let lib = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let init: unsafe extern "C" fn() -> i32 = std::mem::transmute(GetProcAddress(lib, s!("nvmlInit_v2"))?);
        let get: unsafe extern "C" fn(u32, *mut usize) -> i32 = std::mem::transmute(GetProcAddress(lib, s!("nvmlDeviceGetHandleByIndex_v2"))?);
        let read: Read = std::mem::transmute(GetProcAddress(lib, s!("nvmlDeviceGetUtilizationRates"))?);
        let temp: Option<ReadTemp> = GetProcAddress(lib, s!("nvmlDeviceGetTemperature")).map(|p| std::mem::transmute(p));
        let mut device = 0;
        if init() != 0 || get(0, &mut device) != 0 || device == 0 { return None; }
        let mut buf = [0u8; 96];
        let name = GetProcAddress(lib, s!("nvmlDeviceGetName")).and_then(|ptr| {
            let get_name: unsafe extern "C" fn(usize, *mut u8, u32) -> i32 = std::mem::transmute(ptr);
            if get_name(device, buf.as_mut_ptr(), buf.len() as u32) != 0 { return None; }
            Some(std::ffi::CStr::from_bytes_until_nul(&buf).ok()?.to_string_lossy().into_owned())
        }).unwrap_or_else(|| "NVIDIA GPU".into());
        Some(Nv { device, read, temp, name })
    }
}

pub fn usage() -> Option<u32> {
    let nv = NV.get_or_init(connect).as_ref()?;
    let mut util = Util::default();
    (unsafe { (nv.read)(nv.device, &mut util) } == 0 && util.gpu <= 100).then_some(util.gpu)
}

/// GPU temperature in °C. Tries NVML first, then universal Windows WDDM D3DKMT (AMD, Intel, NVIDIA).
pub fn temperature() -> Option<u32> {
    if let Some(nv) = NV.get_or_init(connect).as_ref() {
        if let Some(read_temp) = nv.temp {
            let mut t = 0u32;
            if unsafe { read_temp(nv.device, 0, &mut t) } == 0 && (5..=125).contains(&t) {
                return Some(t);
            }
        }
    }
    wddm_temperature()
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Luid { low_part: u32, high_part: i32 }

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AdapterInfo {
    h_adapter: u32,
    luid: Luid,
    num_of_sources: u32,
    present_move_regions_preferred: i32,
}

#[repr(C)]
struct EnumAdapters2 {
    num_adapters: u32,
    adapters: *mut AdapterInfo,
}

#[repr(C)]
struct QueryAdapterInfo {
    h_adapter: u32,
    kind: u32,
    data: *mut c_void,
    data_size: u32,
}

#[repr(C)]
#[derive(Default)]
struct AdapterPerfData {
    physical_adapter_index: u32,
    memory_frequency: u64,
    max_memory_frequency: u64,
    max_memory_frequency_oc: u64,
    memory_bandwidth: u64,
    pcie_bandwidth: u64,
    fan_rpm: u32,
    power: u32,
    temperature: u32,
    power_state_override: u8,
}

#[repr(C)]
struct CloseAdapter { h_adapter: u32 }

type EnumAdapters2Fn = unsafe extern "system" fn(*mut EnumAdapters2) -> i32;
type QueryAdapterInfoFn = unsafe extern "system" fn(*mut QueryAdapterInfo) -> i32;
type CloseAdapterFn = unsafe extern "system" fn(*mut CloseAdapter) -> i32;

struct Wddm {
    enum_adapters: EnumAdapters2Fn,
    query_info: QueryAdapterInfoFn,
    close_adapter: CloseAdapterFn,
}

static WDDM: OnceLock<Option<Wddm>> = OnceLock::new();

fn connect_wddm() -> Option<Wddm> {
    unsafe {
        let lib = LoadLibraryExW(w!("gdi32.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let enum_adapters: EnumAdapters2Fn = std::mem::transmute(GetProcAddress(lib, s!("D3DKMTEnumAdapters2"))?);
        let query_info: QueryAdapterInfoFn = std::mem::transmute(GetProcAddress(lib, s!("D3DKMTQueryAdapterInfo"))?);
        let close_adapter: CloseAdapterFn = std::mem::transmute(GetProcAddress(lib, s!("D3DKMTCloseAdapter"))?);
        Some(Wddm { enum_adapters, query_info, close_adapter })
    }
}

/// Universal non-admin GPU temperature via Windows WDDM `D3DKMTQueryAdapterInfo(KMTQAITYPE_ADAPTERPERFDATA)`.
pub(crate) fn wddm_temperature() -> Option<u32> {
    const KMTQAITYPE_ADAPTERPERFDATA: u32 = 62;
    let wddm = WDDM.get_or_init(connect_wddm).as_ref()?;
    unsafe {
        let mut e = EnumAdapters2 { num_adapters: 0, adapters: std::ptr::null_mut() };
        if (wddm.enum_adapters)(&mut e) != 0 || e.num_adapters == 0 || e.num_adapters > 128 {
            return None;
        }
        let mut buf = vec![AdapterInfo::default(); e.num_adapters as usize];
        e.adapters = buf.as_mut_ptr();
        if (wddm.enum_adapters)(&mut e) != 0 {
            return None;
        }
        let count = (e.num_adapters as usize).min(buf.len());
        let mut best: Option<u32> = None;
        for info in &buf[..count] {
            let mut pd = AdapterPerfData::default();
            let mut q = QueryAdapterInfo {
                h_adapter: info.h_adapter,
                kind: KMTQAITYPE_ADAPTERPERFDATA,
                data: (&mut pd as *mut AdapterPerfData).cast::<c_void>(),
                data_size: size_of::<AdapterPerfData>() as u32,
            };
            if (wddm.query_info)(&mut q) == 0 && (100..=1250).contains(&pd.temperature) {
                let c = (pd.temperature + 5) / 10;
                best = Some(best.map_or(c, |prev| prev.max(c)));
            }
            let mut ca = CloseAdapter { h_adapter: info.h_adapter };
            let _ = (wddm.close_adapter)(&mut ca);
        }
        best
    }
}

#[cfg(test)]
#[test]
fn live_gpu() {
    let v = usage();
    println!("NVML GPU: {v:?}");
    assert!(v.is_none_or(|x| x <= 100));
}

#[cfg(test)]
#[test]
fn live_gpu_temp() {
    let t = temperature();
    let w = wddm_temperature();
    println!("GPU temp: {t:?}, WDDM temp: {w:?}");
    assert!(t.is_none_or(|x| (5..=125).contains(&x)));
    assert!(w.is_none_or(|x| (5..=125).contains(&x)));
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
