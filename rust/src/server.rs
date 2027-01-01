use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::bus::Bus;

pub struct ServerHandle {
    stop: Arc<AtomicBool>,
    join: Option<thread::JoinHandle<()>>,
}

impl ServerHandle {
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

pub fn start_server(directory: PathBuf, bind_host: &str, port: u16, bus: Bus) -> std::io::Result<ServerHandle> {
    let listener = TcpListener::bind((bind_host, port))?;
    listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = stop.clone();
    let join = thread::spawn(move || {
        while !stop_bg.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, addr)) => {
                    let dir = directory.clone();
                    let bus = bus.clone();
                    let peer = addr.ip().to_string();
                    thread::spawn(move || handle_conn(stream, &peer, &dir, &bus));
                }
                Err(_) => thread::sleep(Duration::from_millis(15)),
            }
        }
    });
    Ok(ServerHandle { stop, join: Some(join) })
}

fn handle_conn(stream: TcpStream, peer: &str, root: &Path, bus: &Bus) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let clone = match stream.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut reader = BufReader::new(clone);
    let mut first = String::new();
    if reader.read_line(&mut first).unwrap_or(0) == 0 {
        return;
    }
    let mut hdr = String::new();
    loop {
        hdr.clear();
        match reader.read_line(&mut hdr) {
            Ok(0) => break,
            Ok(_) => {
                if hdr == "\r\n" || hdr == "\n" {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let req = first.trim_end_matches(['\r', '\n']);
    let mut parts = req.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let version = parts.next().unwrap_or("HTTP/1.1").to_string();

    let (code, reason, ctype, body): (u16, &str, &str, Vec<u8>) = if method != "GET" && method != "HEAD" {
        (405, "Method Not Allowed", "text/plain; charset=utf-8", b"Method Not Allowed".to_vec())
    } else {
        match resolve_file(root, &target) {
            Some(path) => match fs::read(&path) {
                Ok(data) => (200, "OK", content_type(&path), data),
                Err(_) => (404, "Not Found", "text/html; charset=utf-8", not_found_body()),
            },
            None => (404, "Not Found", "text/html; charset=utf-8", not_found_body()),
        }
    };

    let head_only = method == "HEAD";
    let mut resp = Vec::with_capacity(256 + if head_only { 0 } else { body.len() });
    resp.extend_from_slice(
        format!(
            "HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store, must-revalidate\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .as_bytes(),
    );
    if !head_only {
        resp.extend_from_slice(&body);
    }
    let mut out = stream;
    let _ = out.write_all(&resp);
    let _ = out.flush();

    let level = if code < 400 {
        "ok"
    } else if code < 500 {
        "warn"
    } else {
        "err"
    };
    bus.log(&format!("{peer} \"{method} {target} {version}\" {code} -"), level);
}

fn resolve_file(root: &Path, target: &str) -> Option<PathBuf> {
    let path_part = target.split(['?', '#']).next().unwrap_or("/");
    if !path_part.starts_with('/') {
        return None;
    }
    let mut p = root.to_path_buf();
    for raw in path_part.split('/') {
        if raw.is_empty() {
            continue;
        }
        let seg = percent_decode(raw);
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".."
            || seg.contains('/')
            || seg.contains('\\')
            || seg.contains(':')
            || seg.contains('\0')
        {
            return None;
        }
        p.push(seg);
    }
    if p.is_dir() {
        for idx in ["index.html", "index.htm"] {
            let cand = p.join(idx);
            if cand.is_file() {
                return Some(cand);
            }
        }
        return None;
    }
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn content_type(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "txt" | "md" => "text/plain; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "pdf" => "application/pdf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

fn not_found_body() -> Vec<u8> {
    b"<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>404 Not Found</title></head><body><h1>404 Not Found</h1></body></html>".to_vec()
}
