use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::bus::Bus;

pub fn find_frpc(app_dir: &Path) -> Option<PathBuf> {
    let frp_dir = app_dir.join("FRP");
    if !frp_dir.is_dir() {
        return None;
    }
    let entries: Vec<PathBuf> = fs::read_dir(&frp_dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    for want in ["frpc.exe", "frpc"] {
        if let Some(p) = entries.iter().find(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case(want))
                    .unwrap_or(false)
        }) {
            return Some(p.clone());
        }
    }
    None
}

fn shlex_split(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                for c2 in chars.by_ref() {
                    if c2 == '\'' {
                        break;
                    }
                    cur.push(c2);
                }
            }
            '"' => {
                in_word = true;
                while let Some(c2) = chars.next() {
                    match c2 {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some(n) if "\"\\$`".contains(n) => cur.push(n),
                            Some(n) => {
                                cur.push('\\');
                                cur.push(n);
                            }
                            None => cur.push('\\'),
                        },
                        o => cur.push(o),
                    }
                }
            }
            '\\' => {
                in_word = true;
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            c if c.is_whitespace() => {
                if in_word {
                    out.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            c => {
                in_word = true;
                cur.push(c);
            }
        }
    }
    if in_word {
        out.push(cur);
    }
    out
}

pub fn parse_frp_token(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let parts = shlex_split(text);
    if parts.len() == 1 {
        let only = &parts[0];
        if only.contains('/') || only.contains('\\') || only.to_ascii_lowercase().ends_with(".exe") {
            return None;
        }
        return Some(only.clone());
    }
    for (i, part) in parts.iter().enumerate() {
        if part == "-t" && i + 1 < parts.len() {
            return Some(parts[i + 1].clone());
        }
        if let Some(rest) = part.strip_prefix("-t=") {
            if !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
    }
    None
}

pub struct FrpHandle {
    child: Arc<Mutex<Child>>,
    stopping: Arc<AtomicBool>,
}

impl FrpHandle {
    pub fn stop(self) {
        self.stopping.store(true, Ordering::SeqCst);
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub fn spawn_frpc(exe: &Path, token: &str, bus: Bus) -> std::io::Result<FrpHandle> {
    let mut cmd = Command::new(exe);
    cmd.arg("-t")
        .arg(token)
        .current_dir(exe.parent().unwrap_or_else(|| Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn()?;
    if let Some(out) = child.stdout.take() {
        spawn_reader(out, bus.clone());
    }
    if let Some(err) = child.stderr.take() {
        spawn_reader(err, bus.clone());
    }
    let child = Arc::new(Mutex::new(child));
    let stopping = Arc::new(AtomicBool::new(false));

    let c2 = child.clone();
    let s2 = stopping.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_millis(120));
            let status = match c2.lock() {
                Ok(mut g) => g.try_wait(),
                Err(_) => break,
            };
            match status {
                Ok(Some(_)) => break,
                Err(_) => break,
                Ok(None) => {}
            }
        }
        if !s2.load(Ordering::SeqCst) {
            bus.status("failed", "FRP exited, see log");
        }
    });

    Ok(FrpHandle { child, stopping })
}

fn spawn_reader<R: Read + Send + 'static>(reader: R, bus: Bus) {
    thread::spawn(move || {
        let mut buf = BufReader::new(reader);
        let mut raw = Vec::new();
        loop {
            raw.clear();
            match buf.read_until(b'\n', &mut raw) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let line = String::from_utf8_lossy(&raw).trim().to_string();
            if line.is_empty() {
                continue;
            }
            let low = line.to_lowercase();
            let tag = if low.contains("success") {
                "ok"
            } else if low.contains("error") || low.contains("failed") || low.contains("panic") {
                "err"
            } else if low.contains("warn") {
                "warn"
            } else {
                "muted"
            };
            bus.log(&format!("[frpc] {line}"), tag);
            if low.contains("login to server success") {
                bus.status("pending", "Logged in to server, establishing tunnel…");
            } else if low.contains("start error") || low.contains("login to server failed") {
                bus.status("failed", "Connection failed, see log");
            } else if low.contains("success")
                && (low.contains("start proxy")
                    || (low.contains("proxy") && low.contains("start"))
                    || low.contains("running"))
            {
                bus.status("connected", "Connected, tunnel started");
            }
        }
    });
}
