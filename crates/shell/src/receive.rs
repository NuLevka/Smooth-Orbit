//! Own the LocalSend v2 helper for the lifetime of the user's opt-in.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::Mutex,
};
use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::*};

static SERVER: Mutex<Option<Child>> = Mutex::new(None);

fn lock_server() -> std::sync::MutexGuard<'static, Option<Child>> {
    SERVER.lock().unwrap_or_else(|e| e.into_inner())
}

fn dialog(text: &str, ask: bool) -> bool {
    let flags = if ask {
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION
    } else {
        MB_OK | MB_ICONINFORMATION
    };
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from("Smooth Orbit · Передача файлов"),
            flags | MB_SETFOREGROUND,
        ) == IDYES
    }
}

pub fn enable(on: bool, alias: &str) {
    let mut server = lock_server();
    if let Some(mut old) = server.take() {
        drop(old.stdin.take());
        std::thread::spawn(move || {
            let _ = old.wait();
        });
    }
    if !on {
        return;
    }
    let clean_alias: String = alias
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(48)
        .collect();
    let result = std::env::current_exe().and_then(|exe| {
        let mut cmd = Command::new(exe.with_file_name("Silky").join("send.exe"));
        cmd.arg("serve");
        if !clean_alias.is_empty() {
            cmd.arg("-alias").arg(&clean_alias);
        }
        cmd.creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
    });
    let mut child = match result {
        Ok(child) => child,
        Err(e) => {
            std::thread::spawn(move || {
                dialog(&format!("Не удалось включить приём файлов\n{e}"), false)
            });
            return;
        }
    };
    let Some(out) = child.stdout.take() else {
        drop(child.stdin.take());
        let _ = child.kill();
        let _ = child.wait();
        return;
    };
    let pid = child.id();
    *server = Some(child);
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            match v["event"].as_str() {
                Some("incoming") => {
                    let clean = |s: &str| {
                        s.chars()
                            .filter(|c| {
                                !c.is_control()
                                    && !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                            })
                            .take(160)
                            .collect::<String>()
                    };
                    let sender = clean(v["sender"].as_str().unwrap_or("LocalSend"));
                    let Some(files) = v["files"].as_array() else {
                        continue;
                    };
                    let list = files
                        .iter()
                        .take(6)
                        .map(|f| clean(f["name"].as_str().unwrap_or("")))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let size = crate::ui::bytes(v["totalSize"].as_u64().unwrap_or(0));
                    let text = format!(
                        "{sender}\n\n{list}\n\nВсего файлов — {} ({size})\nПринять в «Загрузки»?",
                        files.len()
                    );
                    let cmd = if dialog(&text, true) {
                        "accept"
                    } else {
                        "decline"
                    };
                    let mut guard = lock_server();
                    if let Some(s) = guard.as_mut().filter(|s| s.id() == pid) {
                        if let Some(input) = &mut s.stdin {
                            let _ = writeln!(
                                input,
                                "{}",
                                json!({ "cmd": cmd, "sessionId": v["sessionId"] })
                            );
                        }
                    }
                }
                Some("received") => {
                    std::thread::spawn(|| {
                        dialog("Файлы сохранены в папке «Загрузки».", false)
                    });
                }
                Some("error") => {
                    dialog(
                        v["error"].as_str().unwrap_or("Модуль передачи недоступен"),
                        false,
                    );
                }
                _ => {}
            }
        }
        let mut guard = lock_server();
        if guard.as_ref().is_some_and(|s| s.id() == pid) {
            if let Some(mut c) = guard.take() {
                let _ = c.wait();
            }
            drop(guard);
            dialog(
                "Приём файлов остановлен. Проверь модуль передачи и включи видимость заново.",
                false,
            );
        }
    });
}
