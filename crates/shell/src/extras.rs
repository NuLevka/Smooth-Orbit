use std::path::{Path, PathBuf};

pub fn peek_path() -> Option<PathBuf> {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    [
        PathBuf::from(std::env::var_os("USERPROFILE")?).join(r"AppData\Local\PowerToys"),
        local.join("PowerToys"),
        local.join(r"Programs\PowerToys"),
        PathBuf::from(std::env::var_os("ProgramFiles")?).join("PowerToys"),
    ]
    .into_iter()
    .map(|x| x.join(r"WinUI3Apps\PowerToys.Peek.UI.exe"))
    .find(|x| x.is_file())
}

fn is_builtin_preview(path: &Path) -> bool {
    path.is_dir()
        || path.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "pdf"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "gif"
                    | "bmp"
                    | "tiff"
                    | "webp"
                    | "txt"
                    | "md"
                    | "csv"
                    | "json"
                    | "log"
                    | "xml"
                    | "toml"
                    | "yml"
                    | "yaml"
                    | "rs"
                    | "py"
                    | "js"
                    | "ts"
                    | "tsx"
                    | "jsx"
                    | "cs"
                    | "html"
                    | "css"
                    | "ini"
                    | "cfg"
                    | "conf"
                    | "ps1"
                    | "bat"
                    | "cmd"
                    | "sh"
                    | "sql"
                    | "c"
                    | "cpp"
                    | "h"
                    | "hpp"
                    | "go"
                    | "java"
                    | "rb"
                    | "svg"
            )
        })
}

fn command(path: &Path, paste: bool, prefer_builtin: bool) -> Option<std::process::Command> {
    use std::os::windows::process::CommandExt;
    if !paste && (!prefer_builtin || !is_builtin_preview(path)) {
        if let Some(peek) = peek_path() {
            let mut cmd = std::process::Command::new(peek);
            cmd.arg(path);
            return Some(cmd);
        }
    }
    let exe = crate::modules::convert_exe()
        .or_else(crate::modules::tools_exe)
        .or_else(|| std::env::current_exe().ok().map(|e| e.with_file_name("OrbitTools.exe")))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.creation_flags(0x08000000)
        .arg(if paste { "--paste" } else { "--peek" });
    cmd.arg(path);
    Some(cmd)
}

pub fn run_with_pref(path: &str, paste: bool, prefer_builtin: bool) -> bool {
    let p = Path::new(path);
    p.is_absolute() && (!paste || p.is_dir()) && command(p, paste, prefer_builtin).is_some_and(|mut c| c.spawn().is_ok())
}

pub fn run(path: &str, paste: bool) -> bool {
    run_with_pref(path, paste, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_arguments() {
        let p = Path::new(r"D:\Папка & тест\Новая папка");
        let c = command(p, true, true).unwrap();
        assert_eq!(c.get_args().last(), Some(p.as_os_str()));
        assert!(c.get_args().any(|a| a == "--paste"));
    }

    #[test]
    fn peek_arguments() {
        let pdf = Path::new(r"D:\Example.PDF");
        let c = command(pdf, false, true).unwrap();
        assert!(c.get_args().any(|a| a == "--peek"));
        assert_eq!(c.get_args().last(), Some(pdf.as_os_str()));
        assert!(is_builtin_preview(Path::new(r"D:\code\main.ts")));
        assert!(is_builtin_preview(Path::new(r"D:\config\app.ini")));
        if peek_path().is_some() {
            let p = Path::new(r"D:\Фото и видео\Пример.mp4");
            let c = command(p, false, true).unwrap();
            assert_eq!(c.get_args().collect::<Vec<_>>(), [p.as_os_str()]);
            let c_ext = command(pdf, false, false).unwrap();
            assert_eq!(c_ext.get_args().collect::<Vec<_>>(), [pdf.as_os_str()]);
        }
    }
}
