use crate::{app::App, jobs::Msg, state::*, ui::*, views::topic};
use smooth_core::{rect,stash::StashKind};
use smooth_platform::util;
use serde_json::{Value,json};
use std::{path::Path,process::{Command,Stdio},os::windows::process::CommandExt,io::Write};

#[derive(Default)]
pub struct Parcel {
    pub files:Vec<String>,
    pub generation:u64,
    pub busy:bool,
    pub page:String,
    pub note:String,
    pub peers:Vec<Value>,
    pub output:Option<String>,
    pub offset:usize,
}
fn formats(files:&[String],bar:&smooth_core::config::Bar)->Vec<&'static str>{
    let mut list=vec!["jpg","png","webp","pdf","bmp","tiff","mp4","webm","gif","mp3","wav","flac","m4a"];
    for path in files {
        let ext=Path::new(path).extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        let options:&[&str]=match ext.as_str(){
            "jpg"|"jpeg"|"heic"|"png"|"webp"|"bmp"|"avif"|"tiff"|"tif"|"svg"|"ico"=> &["png","jpg","webp","pdf","bmp","tiff"],
            "mp4"|"mov"|"m4v"|"mkv"|"avi"|"webm"|"gif"=> &["mp4","webm","gif","mp3","wav","m4a"],
            "aac"|"flac"|"m4a"|"mp3"|"ogg"|"opus"|"wav"|"wma"=> &["mp3","wav","flac","m4a"],
            "pdf"=> &["png","jpg"],
            "docx"|"doc"|"xlsx"|"xls"|"pptx"|"ppt"=> &["pdf"],
            _=> &[],
        };
        list.retain(|v| options.contains(v) && *v!=ext && !(ext=="jpeg"&&*v=="jpg"));
    }
    if !bar.conversion_pdf {
        if files.iter().any(|f| f.to_ascii_lowercase().ends_with(".pdf")) { list.clear(); }
        list.retain(|f| *f!="pdf");
    }
    if !bar.conversion_media {
        list.retain(|f| !matches!(*f,"mp4"|"webm"|"gif"|"mp3"|"wav"|"flac"|"m4a"));
    }
    list
}
fn job(action:&str,files:Vec<String>,peer:Option<Value>)->Result<Value,String>{
    let dir=std::env::current_exe().map_err(|e|e.to_string())?.with_file_name("Silky");
    let (mut cmd,payload)=if action=="scan"||action=="send"{
        (Command::new(dir.join("send.exe")),json!({"peer":peer,"files":files}))
    }else{
        let converter=dir;
        let mut cmd=Command::new(converter.join("Silky.exe"));
        cmd.current_dir(converter);
        (cmd,json!(files))
    };
    let mut child=cmd.arg(action).creation_flags(0x08000000).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e|e.to_string())?;
    if let Some(mut w)=child.stdin.take(){let _=w.write_all(payload.to_string().as_bytes());}
    let out=child.wait_with_output().map_err(|e|e.to_string())?;
    let v:Value=serde_json::from_slice(&out.stdout).map_err(|_|"Не удалось получить ответ от модуля".to_string())?;
    if let Some(e)=v["error"].as_str(){return Err(e.chars().take(110).collect())}
    if !out.status.success(){return Err("Операция не завершена".into())}
    Ok(v)
}
impl App{
    pub fn parcel_action(&mut self,action:String){
        let bar = &self.st.cfg.bar;
        if !bar.localsend && (matches!(action.as_str(), "receive" | "scan" | "send" | "next") || action.starts_with("peer:")) { return; }
        if action=="dashboard" {
            if !bar.localsend { return self.parcel_action("pick".into()); }
            if self.panel()==Some(&What::Parcel) {self.close(true);return}
            if !self.st.parcel.busy {self.st.parcel.files.clear();self.st.parcel.page.clear();}
            self.open(What::Parcel,None,None);
            return
        }
        if action=="receive" {
            self.set(|c| c.bar.receive_files ^= true);
            self.dirty |= topic::VIEW;
            return
        }
        if action=="downloads" {
            if let Some(home)=std::env::var_os("USERPROFILE") {
                let folder=Path::new(&home).join("Downloads");
                let _=std::fs::create_dir_all(&folder);
                let _=Command::new("explorer.exe").arg(folder).spawn();
            }
            return
        }
        if action=="pick" {
            if self.st.parcel.busy {self.open(What::Parcel,None,None);return}
            let link=self.link.clone();
            self.close(true);
            let _=std::thread::Builder::new().name("choose-files".into()).spawn(move ||{if let Some(files)=crate::pick::parcel_files(){link.send(Msg::PickedFiles(files));}});
            return
        }
        let s=&mut self.st.parcel;
        if s.busy || s.files.is_empty(){return}
        let mut peer=None;
        let mut op=action.as_str();
        if let Some(id)=op.strip_prefix("peer:"){
            peer=id.parse::<usize>().ok().and_then(|i|s.peers.get(i)).cloned();
            if peer.is_none(){return}
            op="send";
        }
        match op{
            "keep"=>{let f=s.files.clone();self.keep(StashKind::Files(f));self.close(true);self.say(smooth_core::APP,"Файлы в хранилище");return},
            "home"=>{s.page.clear();s.note.clear();s.output=None;self.dirty|=topic::VIEW;return},
            "next"=>{s.offset=if s.offset+3<s.peers.len(){s.offset+3}else{0};self.dirty|=topic::VIEW;return},
            "scan"=>{s.peers.clear();s.offset=0;s.note="Ищу устройства в локальной сети…".into()},
            "send" if peer.is_some()=>s.note=format!("Ожидаю приёма · {}",peer.as_ref().unwrap()["alias"].as_str().unwrap_or("LocalSend")),
            format if bar.conversion && formats(&s.files,bar).contains(&format)=>s.note=format!("Конвертирую в {}…",format.to_uppercase()),
            _=>return,
        }
        s.busy=true;s.page="busy".into();s.generation+=1;
        let (id,files,link,op)=(s.generation,s.files.clone(),self.link.clone(),op.to_string());
        self.dirty|=topic::VIEW;
        util::thread("parcel",move ||{let r=job(&op,files,peer);link.send(Msg::Parcel(id,op,r));});
    }
    pub fn parcel_done(&mut self,id:u64,op:String,result:Result<Value,String>){
        let visible=self.panel()==Some(&What::Parcel);
        let s=&mut self.st.parcel;
        if s.generation!=id{return}
        s.busy=false;s.output=None;s.page="done".into();
        match result{
            Err(e)=>{s.page="error".into();s.note=e;}
            Ok(_) if op=="scan" && !self.st.cfg.bar.localsend=>s.page.clear(),
            Ok(v) if op=="scan"=>{s.peers=v["peers"].as_array().cloned().unwrap_or_default();s.page="peers".into();s.note="Устройства рядом".into();}
            Ok(_) if op=="send"=>s.note=format!("Отправлено файлов: {}",s.files.len()),
            Ok(v)=>{s.output=v["outputs"][0].as_str().map(String::from);s.note=format!("{} · сохранено рядом с оригиналом",op.to_uppercase());}
        }
        let note=s.note.clone();
        if !visible && op!="scan"{self.say(smooth_core::APP,&note);}
        self.dirty|=topic::VIEW;
    }
}
fn action(key:&str)->Act{Act::Parcel(key.into())}
pub fn waves_icon(ui: &Ui, r: smooth_core::Rect, receiving: bool, ink: smooth_core::color::Color) {
    let c=ui.c;
    let (x,y)=(r.cx(),r.cy()-0.7);
    for radius in [4.5,8.,11.5]{
        ui.p.arc(x,y,radius,1.55,0.61,1.39,ink);
    }
    ui.p.circle(x,y,1.6,ink);
    if receiving {
        ui.p.circle(x+10.,y-9.,3.2,c.good);
    }
    for i in 0..10{
        let dy=i as f32;
        let half=0.65+0.48*dy;
        ui.p.fill(rect(x-half,y+3.+dy,2.*half,1.2),0.6,ink);
    }
}

pub fn draw(ui:&mut Ui){
    let (s,c)=(&ui.st.parcel,ui.c);
    let mut a=ui.p.area().inset(18.0,16.0);
    let mut h=a.cut_top(42.0);
    ui.icon_button(h.cut_right(32.0).center(30.0,30.0),g::CLOSE,"Закрыть",Act::Close);
    if s.files.is_empty() {
        let on=ui.st.cfg.bar.receive_files;
        let logo=h.cut_left(42.);
        ui.p.fill(logo,14.,c.accent);
        waves_icon(ui,logo,false,smooth_core::color::rgb(0xffffff));
        h.cut_left(12.);
        ui.text("LocalSend",h.cut_top(23.),18.,600,c.text);
        ui.text("Windows · macOS · Android · iOS",h,12.,400,c.dim);
        a.cut_top(18.);
        let row=a.cut_top(72.);
        ui.card(row);
        let mut label=row.inset(14.,12.);
        label.cut_right(58.);
        ui.text("Видимость ПК",label.cut_top(24.),14.,600,c.text);
        let alias=std::env::var("COMPUTERNAME").unwrap_or_else(|_|"Smooth PC".into());
        let hint=if on {format!("{}  ·  Приём с подтверждением",alias)} else {"Приём выключен".into()};
        ui.text(&hint,label,12.,400,c.dim);
        ui.toggle(row,14.,12.,on,"Видимость ПК",action("receive"));
        a.cut_top(14.);
        let mut buttons=a.cut_top(44.);
        let left=buttons.cut_left(buttons.w*0.56);
        buttons.cut_left(10.);
        ui.button(left,Some(g::CAST),"Отправить файлы",Kind::Primary,action("pick"));
        ui.button(buttons,Some(g::FOLDER),"Загрузки",Kind::Normal,action("downloads"));
        a.cut_top(13.);
        ui.center("Перетащи файлы на значок для быстрой отправки",a.cut_top(24.),12.,400,c.dim);
        ui.center("Обмен с Windows, macOS, Android и iOS в одной сети",a.cut_top(21.),12.,400,c.dim);
        return
    }
    let name=s.files.first().and_then(|f|Path::new(f).file_name()).unwrap_or_default().to_string_lossy();
    let title=if s.files.len()>1{format!("Файлов: {}  ·  {}",s.files.len(),name)}else{name.into_owned()};
    let icon=h.cut_left(42.0).center(38.0,38.0);
    ui.p.fill(icon,12.0,c.accent.alpha(0.16));
    ui.p.icon(g::FOLDER,icon,18.0,c.accent);h.cut_left(10.0);
    ui.text(&title,h.cut_top(22.0),14.0,600,c.text);
    ui.text(match s.page.as_str(){""=>"Выбери действие","peers"=>"LocalSend",_=>smooth_core::APP},h,11.5,400,c.dim);
    a.cut_top(14.0);
    if s.page=="peers"{
        let mut row=a.cut_top(30.0);
        ui.button(row.cut_right(90.0),None,"Обновить",Kind::Normal,action("scan"));
        if s.peers.len()>3{ui.button(row.cut_right(68.0),None,"Ещё",Kind::Quiet,action("next"));}
        ui.text("Устройства рядом",row,13.0,600,c.dim);a.cut_top(6.0);
        if s.peers.is_empty(){
            ui.center("Открой LocalSend на телефоне или другом ПК",a.cut_top(64.0),14.0,600,c.text);
            ui.center("Проверь Wi-Fi и доступ к локальной сети",a.cut_top(24.0),12.0,400,c.dim);
        }
        for (i,p) in s.peers.iter().enumerate().skip(s.offset).take(3){
            let mut r=a.cut_top(46.0).inset(0.0,2.0);
            let name=p["alias"].as_str().unwrap_or("LocalSend");
            ui.card(r);ui.spot(r,name,12.0,action(&format!("peer:{i}")));
            ui.p.icon(if p["deviceType"]=="mobile"{'\u{E8EA}'}else{g::SCREEN},r.cut_left(44.0),17.0,c.accent);
            ui.p.icon(g::RIGHT,r.cut_right(32.0),12.0,c.dim);
            ui.right(p["ip"].as_str().unwrap_or(""),r.cut_right(116.0),11.5,400,c.dim);
            ui.text(name,r,13.5,600,c.text);
        }
        ui.button(a.cut_bottom(32.0),Some(g::BACK),"Назад",Kind::Quiet,action("home"));
    }else if !s.page.is_empty(){
        let r=a.cut_top(76.0);
        ui.p.icon(if s.busy{g::BOLT}else if s.page=="error"{g::CLOSE}else{g::CHECK},r,28.0,c.accent);
        ui.center(&s.note,a.cut_top(56.0),13.0,600,c.text);
        if let Some(path)=&s.output{ui.button(a.cut_top(34.0),Some(g::FOLDER),"Показать результат",Kind::Primary,Act::Reveal(path.clone()));}
        if !s.busy{ui.button(a.cut_bottom(32.0),Some(g::BACK),"К действиям",Kind::Quiet,action("home"));}
    }else{
        if ui.st.cfg.bar.conversion {
        let fs=formats(&s.files,&ui.st.cfg.bar);
        let mut row=a.cut_top(26.0);
        ui.right("Circularity",row.cut_right(96.0),11.5,400,c.dim);
        ui.text("Конвертировать",row,13.5,600,c.text);
        a.cut_top(5.0);
        let grid=a.cut_top(88.0);
        if fs.is_empty(){ui.center("Для этого типа нет общих форматов",grid,12.0,400,c.dim);}
        let w=(grid.w-16.0)/3.0;
        for (i,k) in fs.iter().take(6).enumerate(){
            let r=rect(grid.x+(i%3) as f32*(w+8.0),grid.y+(i/3) as f32*46.0,w,39.0);
            ui.p.fill(r,12.0,c.track);ui.spot(r,k,12.0,action(k));ui.center(&k.to_uppercase(),r,13.0,600,c.text);
        }
        a.cut_top(10.0);
        }
        let mut row=a.cut_bottom(68.0);
        if !ui.st.cfg.bar.localsend {
            ui.button(row, Some(g::STASH), "Отложить", Kind::Normal, action("keep"));
            return;
        }
        let left=row.cut_left((row.w-9.0)*0.56);row.cut_left(9.0);
        for (r,gl,label,sub,key) in [(left,g::CAST,"LocalSend","Выбрать устройство","scan"),(row,g::STASH,"Отложить","В хранилище","keep")]{
            ui.p.fill(r,16.0,if key=="scan"{c.accent.alpha(0.18)}else{c.card});
            ui.spot(r,label,16.0,action(key));
            let mut t=r;ui.p.icon(gl,t.cut_left(44.0),19.0,if key=="scan"{c.accent}else{c.dim});
            t.cut_top(13.0);ui.text(label,t.cut_top(23.0),13.5,600,c.text);ui.text(sub,t.cut_top(18.0),11.0,400,c.dim);
        }
    }
}
