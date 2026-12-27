// PDH English paths work on localized Windows. Only sampled with the CPU panel visible.
use std::collections::HashMap;
#[link(name="pdh",kind="raw-dylib")]
extern "system" {
    fn PdhOpenQueryW(src:*const u16,user:usize,q:*mut usize)->u32;
    fn PdhAddEnglishCounterW(q:usize,path:*const u16,user:usize,c:*mut usize)->u32;
    fn PdhCollectQueryData(q:usize)->u32;
    fn PdhGetFormattedCounterArrayW(c:usize,fmt:u32,size:*mut u32,n:*mut u32,data:*mut Row)->u32;
    fn PdhCloseQuery(q:usize)->u32;
}
#[repr(C)]
struct Row { name:*const u16, status:u32, value:f64 }
pub struct Query(usize,usize);
impl Drop for Query{fn drop(&mut self){unsafe{PdhCloseQuery(self.0);}}}
pub type Loads=HashMap<u32,Vec<(String,f32)>>;
fn add(loads:&mut Loads,name:&str,value:f64){
    if !value.is_finite() || value<=0.0 {return}
    let Some((pid,engine))=name.strip_prefix("pid_").and_then(|s|s.split_once("_luid_")) else{return};
    let Ok(pid)=pid.parse::<u32>() else{return};
    loads.entry(pid).or_default().push((engine.to_owned(),(value/100.0) as f32));
}
impl Query{
    pub fn open()->Result<Self,u32>{unsafe{
        let mut q=0;
        let err=PdhOpenQueryW(std::ptr::null(),0,&mut q);
        if err!=0{return Err(err)}
        let mut query=Self(q,0);
        let path:Vec<u16>=r"\GPU Engine(*)\Utilization Percentage".encode_utf16().chain([0]).collect();
        let err=PdhAddEnglishCounterW(q,path.as_ptr(),0,&mut query.1);
        if err!=0{return Err(err)}
        let err=PdhCollectQueryData(q);
        if err!=0{return Err(err)}
        Ok(query)
    }}
    pub fn read(&mut self)->Result<Loads,u32>{unsafe{
        let err=PdhCollectQueryData(self.0);
        if err!=0{return Err(err)}
        let (mut bytes,mut count)=(0,0);
        let mut data=Vec::<u64>::new();
        for _ in 0..4{
            let ptr=if data.is_empty(){std::ptr::null_mut()}else{data.as_mut_ptr().cast::<Row>()};
            let err=PdhGetFormattedCounterArrayW(self.1,0x200,&mut bytes,&mut count,ptr);
            if err==0x800007d2 && bytes>0 && bytes<32_000_000 {
                data.resize((bytes as usize).div_ceil(8),0); continue
            }
            if err!=0{return Err(err)}
            let mut out=Loads::new();
            if count==0{return Ok(out)}
            if count as usize*size_of::<Row>()>data.len()*8{return Err(13)}
            for row in std::slice::from_raw_parts(ptr,count as usize){
                if row.status>1 || row.value<=0.0 || row.name.is_null(){continue}
                let end=data.as_ptr() as usize+data.len()*8;
                let start=row.name as usize;
                if start<data.as_ptr() as usize || start>=end || start%2!=0{continue}
                let chars=std::slice::from_raw_parts(row.name,((end-start)/2).min(1024));
                if let Some(len)=chars.iter().position(|&x|x==0){add(&mut out,&String::from_utf16_lossy(&chars[..len]),row.value)}
            }
            return Ok(out)
        }
        Err(13)
    }}
}
#[test]
#[ignore = "requires Windows GPU performance counters"]
fn live(){
    let mut q=Query::open().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1150));
    let loads=q.read().unwrap();
    println!("{} active PIDs: {:?}",loads.len(),loads.values().flatten().take(4).collect::<Vec<_>>());
}

