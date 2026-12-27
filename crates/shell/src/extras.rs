use std::path::{Path,PathBuf};
pub fn peek_path()->Option<PathBuf>{
    let local=PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    [PathBuf::from(std::env::var_os("USERPROFILE")?).join(r"AppData\Local\PowerToys"),local.join("PowerToys"),local.join(r"Programs\PowerToys"),PathBuf::from(std::env::var_os("ProgramFiles")?).join("PowerToys")]
        .into_iter().map(|x|x.join(r"WinUI3Apps\PowerToys.Peek.UI.exe")).find(|x|x.is_file())
}
fn command(path:&Path,paste:bool)->Option<std::process::Command>{
    let exe=if paste{
        std::env::current_exe().ok()?.parent()?.join(r"PasteIntoFile-5.6.2\PasteIntoFile.exe")
    }else{peek_path()?};
    let mut cmd=std::process::Command::new(exe);
    if paste{cmd.args(["paste","--autosave=false","--clear=false","--directory"]);}
    cmd.arg(path);
    Some(cmd)
}
pub fn run(path:&str,paste:bool)->bool{
    let p=Path::new(path);
    p.is_absolute() && (!paste || p.is_dir()) && command(p,paste).is_some_and(|mut c|c.spawn().is_ok())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn paste_arguments(){
        let p=Path::new(r"D:\Папка & тест\Новая папка");
        let c=command(p,true).unwrap();
        assert_eq!(c.get_args().last(),Some(p.as_os_str()));
        assert!(c.get_args().any(|a|a=="--autosave=false"));
    }
    #[test] fn peek_arguments(){
        if peek_path().is_some(){
            let p=Path::new(r"D:\Фото и видео\Пример.png");
            let c=command(p,false).unwrap();
            assert_eq!(c.get_args().collect::<Vec<_>>(),[p.as_os_str()]);
        }
    }
}

