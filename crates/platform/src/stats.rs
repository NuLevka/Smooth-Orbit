//! Processor, memory, disks, network traffic. Read only while something shows them.
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    pub gpu: Option<u32>,
    pub gpu_temp: Option<u32>,
    pub gpu_top: Option<Vec<(String,f32)>>,
    pub gpu_error: Option<u32>,
    /// 0–1.
    pub cpu: f32,
    pub cpu_temp: Option<u32>,
    pub cpu_temp_source: Option<&'static str>,
    pub cpu_status: Option<String>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub link_load: Option<f32>,
    pub down: f64,
    pub up: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
}

#[derive(Default)]
pub struct Sampler {
    engines: Option<crate::engines::Query>,
    counter_error: Option<u32>,
    temps: crate::temps::TempSampler,
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant,u32)>,
    /// Idle time and clock of each drive, by its number.
    drives: std::collections::HashMap<u32, (i64, i64)>,
    per_process: std::collections::HashMap<u32, u64>,
    process_total: u64,
}

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
static SENSORS: AtomicU8 = AtomicU8::new(3);
pub fn enable_temperatures(cpu: bool, gpu: bool) {
    SENSORS.store(cpu as u8 | ((gpu as u8) << 1), Relaxed);
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    pub fn sample(&mut self) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx,tx,iface,rx_rate,tx_rate)=traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0,t0,at,_))=self.net.filter(|x|x.3==iface){
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx,tx,now,iface));
        let mut disks = disks();
        self.activity(&mut disks);
        let sensors = SENSORS.load(Relaxed);
        let tr = self.temps.sample(sensors & 1 != 0, sensors & 2 != 0);
        Stats { link_load:link_load(down,up,rx_rate,tx_rate),gpu_top: None, gpu_error: None, gpu: crate::gpu::usage(), gpu_temp: tr.gpu, cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 }, cpu_temp: tr.cpu, cpu_temp_source: tr.cpu_source, cpu_status: if sensors & 1 != 0 && tr.cpu.is_none() { crate::temps::cpu_status() } else { None }, mem_used: m.ullTotalPhys - m.ullAvailPhys, mem_total: m.ullTotalPhys, disks, down, up }
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = std::collections::HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_times(n)) else { continue };
            seen.insert(n, now);
            d.busy = self.drives.get(&n).map_or(0.0, |was| busy(*was, now));
        }
        self.drives = seen;
    }

    pub fn engine_sample(&mut self, now:&mut Stats, active:bool) {
        if !active || now.gpu.is_none() { self.engines=None;self.counter_error=None;return }
        if self.counter_error.is_none(){
            if let Some(q)=&mut self.engines {
                match q.read() {
                    Ok(loads)=>{now.gpu_top=Some(rank_windows(loads));return}
                    Err(e)=>{self.counter_error=Some(e);self.engines=None;}
                }
            }else{
                match crate::engines::Query::open() {
                    Ok(q)=>self.engines=Some(q),
                    Err(e)=>self.counter_error=Some(e),
                }
            }
        }
        now.gpu_top=crate::gpu::process_loads().map(|loads|rank_windows(loads));
        if now.gpu_top.is_none(){now.gpu_error=self.counter_error;}
    }

    /// The hungriest programs, processes of one program added together.
    pub fn top(&mut self, n: usize, by_memory: bool) -> Vec<Process> {
        let mut out: Vec<Process> = vec![];
        let mut seen = std::collections::HashMap::new();
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                    let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let (mut buf, mut len) = ([0u16; 1024], 1024u32);
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let used = ft(k) + ft(u);
                    let cpu = self.per_process.get(&pid).map_or(0.0, |old| used.saturating_sub(*old) as f32 / dt as f32);
                    seen.insert(pid, used);
                    if !exe.is_empty() {
                        match out.iter_mut().find(|o| o.exe == exe) {
                            Some(o) => {
                                o.cpu += cpu;
                                o.memory += c.PrivateUsage as u64;
                            }
                            None => out.push(Process { exe, cpu, memory: c.PrivateUsage as u64 }),
                        }
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        if by_memory {
            out.sort_by_key(|p| std::cmp::Reverse(p.memory));
        } else {
            out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
        }
        out.truncate(n);
        out
    }
}

fn rank_windows(loads:crate::engines::Loads)->Vec<(String,f32)>{
    let names=std::cell::OnceCell::new();
    gpu_rank(loads,|pid|process_name(pid).or_else(||names.get_or_init(snapshot_names).get(&pid).cloned()))
}
fn snapshot_names()->std::collections::HashMap<u32,String>{
    let mut names=std::collections::HashMap::new();
    unsafe {
        let Ok(s)=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0) else{return names};
        let mut e=PROCESSENTRY32W{dwSize:size_of::<PROCESSENTRY32W>() as u32,..Default::default()};
        let mut more=Process32FirstW(s,&mut e).is_ok();
        while more{
            let len=e.szExeFile.iter().position(|v|*v==0).unwrap_or(e.szExeFile.len());
            if len>0{names.insert(e.th32ProcessID,String::from_utf16_lossy(&e.szExeFile[..len]));}
            more=Process32NextW(s,&mut e).is_ok();
        }
        let _=CloseHandle(s);
    }
    names
}
#[test]
fn snapshot_has_self(){assert!(snapshot_names().contains_key(&std::process::id()));}
fn process_name(pid:u32)->Option<String>{
    unsafe {
        let handle=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,false,pid).ok()?;
        let (mut text,mut n)=([0u16;2048],2048u32);
        let ok=QueryFullProcessImageNameW(handle,PROCESS_NAME_WIN32,PWSTR(text.as_mut_ptr()),&mut n);
        let _=CloseHandle(handle);
        ok.ok()?;
        Some(String::from_utf16_lossy(&text[..n as usize]))
    }
}

// Add instances of one executable on the same engine, then take its busiest engine.
fn gpu_rank(loads:crate::engines::Loads,resolve:impl Fn(u32)->Option<String>)->Vec<(String,f32)>{
    use std::collections::HashMap;
    let mut groups:HashMap<String,HashMap<String,f32>>=HashMap::new();
    for (pid,values) in loads {
        let exe=resolve(pid).unwrap_or_else(||format!("PID {pid}"));
        let group=groups.entry(exe).or_default();
        for (engine,load) in values{ *group.entry(engine).or_default()+=load; }
    }
    let mut out:Vec<_>=groups.into_iter().map(|(exe,v)|(exe,v.into_values().fold(0.0,f32::max).min(1.0)))
        .filter(|(_,v)|*v>=0.0005).collect();
    out.sort_by(|a,b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out.truncate(6);
    out
}
#[test]
fn gpu_grouping(){
    let loads=[(1,vec![("3D".into(),0.23),("Copy".into(),0.17)]),(2,vec![("3D".into(),0.12)]),(3,vec![("3D".into(),0.27)])].into_iter().collect();
    let v=gpu_rank(loads,|p|Some(if p<3{"browser"}else{"game"}.into()));
    assert_eq!(v[0].0,"browser");assert!((v[0].1-0.35).abs()<0.0001);assert_eq!(v.len(),2);
}
// Full-duplex capacity is independent in each direction.
fn link_load(down:f64,up:f64,rx:u64,tx:u64)->Option<f32>{
    if [rx,tx].iter().any(|r|*r==0||*r==u64::MAX){return None}
    Some(((down*8./rx as f64).max(up*8./tx as f64)).clamp(0.,1.) as f32)
}
#[test]
fn link_units(){
    assert_eq!(link_load(12500000.,6250000.,1000000000,100000000),Some(0.5));
    assert_eq!(link_load(1.,1.,0,0),None);
    assert_eq!(link_load(100.,100.,100,100),Some(1.));
}
fn traffic() -> (u64,u64,u32,u64,u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0,0,0,0,0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0,0,0,0,0);
        }
        (row.InOctets,row.OutOctets,i,row.ReceiveLinkSpeed,row.TransmitLinkSpeed)
    }
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// Ask a drive something that needs no rights and does not wake it up.
fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let (mut out, mut n) = (T::default(), 0u32);
        let done = DeviceIoControl(h, code, None, 0, Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| out)
    }
}
/// The number of the drive a letter is on. A volume over several drives has none.
fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
fn drive_times(n: u32) -> Option<(i64, i64)> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| (p.IdleTime, p.QueryTime))
}

/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.filter(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) == FIXED }).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed()
        .into_iter()
        .filter_map(|letter| unsafe {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, busy: 0.0 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
}
