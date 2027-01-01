#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bus;
mod frp;
mod server;
mod win;

use std::borrow::Cow;
use std::fs;
use std::net::{IpAddr, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::http::Response;
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use wry::{WebViewBuilder, NewWindowResponse};

use bus::Bus;
use frp::FrpHandle;
use server::ServerHandle;

const FRP_GITHUB_URL: &str = "https://github.com/fatedier/frp";
const HTML: &str = include_str!("../ui/index.html");

struct AppState {
    app_dir: PathBuf,
    hwnd: isize,
    has_frp: bool,
    frp_bin: Option<PathBuf>,
    lan_ips: Vec<String>,
    default_file: String,
    server: Option<ServerHandle>,
    frp_handle: Option<FrpHandle>,
    running: bool,
    url: String,
    lan_url: String,
    lan_on: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = fs::create_dir_all(app_dir.join("FRP"));
    let frp_bin = frp::find_frpc(&app_dir);
    let default_file = {
        let p = app_dir.join("index.html");
        if p.is_file() {
            p.to_string_lossy().replace('\\', "/")
        } else {
            String::new()
        }
    };
    let lan_ips = lan_addresses();

    let event_loop = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let (ww, wh, wx, wy) = {
        let mon = event_loop.primary_monitor();
        let scale = mon.as_ref().map(|m| m.scale_factor()).unwrap_or(1.0);
        let (sw, sh) = mon
            .as_ref()
            .map(|m| {
                let s = m.size();
                (s.width as i32, s.height as i32)
            })
            .unwrap_or((1280, 800));
        let (wx, wy, w, h) = win::work_area().unwrap_or((0, 0, sw, sh));
        (w as f64 / scale, h as f64 / scale, wx as f64 / scale, wy as f64 / scale)
    };
    let w = (ww - 24.0).clamp(640.0, 760.0);
    let h = (wh - 24.0).clamp(560.0, 760.0);
    let x = wx + ((ww - w) / 2.0).max(0.0);
    let y = wy + ((wh - h) / 3.0).max(0.0);

    let window = WindowBuilder::new()
        .with_title("PageServeRustInternationalEdition")
        .with_inner_size(LogicalSize::new(w, h))
        .with_min_inner_size(LogicalSize::new(640.0, 520.0))
        .with_position(LogicalPosition::new(x, y))
        .build(&event_loop)?;

    let hwnd = match window.window_handle()?.as_raw() {
        RawWindowHandle::Win32(h) => h.hwnd.get() as isize,
        _ => 0,
    };
    win::set_dark_titlebar(hwnd);
    win::set_window_icon(hwnd);

    let state = Arc::new(Mutex::new(AppState {
        app_dir,
        hwnd,
        has_frp: frp_bin.is_some(),
        frp_bin,
        lan_ips,
        default_file,
        server: None,
        frp_handle: None,
        running: false,
        url: String::new(),
        lan_url: String::new(),
        lan_on: false,
    }));

    let ipc_bus = Bus::new(proxy.clone());
    let ipc_state = state.clone();
    let webview = WebViewBuilder::new()
        .with_custom_protocol("pageserve".into(), |_id, _req| {
            Response::builder()
                .header("Content-Type", "text/html; charset=utf-8")
                .body(Cow::Borrowed(HTML.as_bytes()))
                .unwrap()
        })
        .with_url("http://pageserve.localhost/index.html")
        .with_background_color((16, 18, 24, 255))
        .with_navigation_handler(|url| url.starts_with("http://pageserve.localhost/"))
        .with_new_window_req_handler(|_url, _features| NewWindowResponse::Deny)
        .with_ipc_handler(move |req| {
            handle_ipc(req.body(), &ipc_state, &ipc_bus);
        })
        .build(&window)?;

    let loop_state = state;
    let close_bus = Bus::new(proxy);
    event_loop.run(move |event: Event<'_, String>, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(js) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if let Ok(mut st) = loop_state.lock() {
                    do_stop(&mut st, &close_bus);
                }
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn handle_ipc(text: &str, state: &Arc<Mutex<AppState>>, bus: &Bus) {
    let msg: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cmd = msg.get("cmd").and_then(Value::as_str).unwrap_or("");
    match cmd {
        "ready" => {
            let st = state.lock().unwrap();
            bus.emit(json!({
                "type": "init",
                "hasFrp": st.has_frp,
                "defaultFile": st.default_file,
                "lanIps": st.lan_ips,
                "frpUrl": FRP_GITHUB_URL,
            }));
        }
        "browse" => {
            let (hwnd, app_dir, current) = {
                let st = state.lock().unwrap();
                (st.hwnd, st.app_dir.clone(), str_field(&msg, "current"))
            };
            let cur = PathBuf::from(current.trim().trim_matches('"'));
            let initial = cur
                .parent()
                .filter(|p| p.is_dir())
                .map(Path::to_path_buf)
                .unwrap_or(app_dir);
            if let Some(path) = win::open_file_dialog(hwnd, Some(&initial)) {
                bus.emit(json!({ "type": "filePicked", "path": path }));
            }
        }
        "start" => {
            let file = str_field(&msg, "file");
            let port = str_field(&msg, "port");
            let auto_open = bool_field(&msg, "autoOpen");
            let lan = bool_field(&msg, "lan");
            let frp_on = bool_field(&msg, "frp");
            let token = str_field(&msg, "token");
            let mut st = state.lock().unwrap();
            if st.running {
                return;
            }
            do_start(&mut st, bus, &file, &port, auto_open, lan, frp_on, &token);
        }
        "stop" => {
            let mut st = state.lock().unwrap();
            do_stop(&mut st, bus);
        }
        "openBrowser" => {
            let url = state.lock().unwrap().url.clone();
            if !url.is_empty() {
                win::open_external(&url);
            }
        }
        "openUrl" => {
            let url = str_field(&msg, "url");
            if url.starts_with("http://") || url.starts_with("https://") {
                win::open_external(&url);
            }
        }
        "copy" => {
            let text = str_field(&msg, "text");
            if !text.is_empty() && win::copy_to_clipboard(&text) {
                bus.emit(json!({ "type": "copied" }));
            }
        }
        _ => {}
    }
}

fn str_field(msg: &Value, key: &str) -> String {
    msg.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn bool_field(msg: &Value, key: &str) -> bool {
    msg.get(key).and_then(Value::as_bool).unwrap_or(false)
}

#[allow(clippy::too_many_arguments)]
fn do_start(
    st: &mut AppState,
    bus: &Bus,
    file: &str,
    port_text: &str,
    auto_open: bool,
    lan: bool,
    frp_on: bool,
    token_raw: &str,
) {
    let target = file.trim().trim_matches('"');
    if target.is_empty() {
        bus.error("Missing file", "Please choose or enter an HTML file path first.");
        return;
    }
    let raw = PathBuf::from(target);
    let path = if raw.is_absolute() {
        raw
    } else {
        std::env::current_dir().unwrap_or_default().join(raw)
    };
    let (directory, url_path) = if path.is_file() {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let parent = path.parent().map(Path::to_path_buf).unwrap_or_else(|| st.app_dir.clone());
        (parent, format!("/{}", percent_encode(&name)))
    } else if path.is_dir() {
        (path.clone(), "/".to_string())
    } else {
        bus.error("Path not found", &format!("File or folder not found:\n{}", path.display()));
        return;
    };

    let port_trim = port_text.trim();
    let port: u16 = match port_trim.parse::<u32>() {
        Ok(p) if (1..=65535).contains(&p) => p as u16,
        _ => {
            bus.error("Invalid port", "Port must be an integer between 1 and 65535.");
            return;
        }
    };

    let mut frp_token: Option<String> = None;
    if st.has_frp && frp_on {
        match frp::parse_frp_token(token_raw) {
            Some(t) if !t.is_empty() && !t.chars().any(|c| c.is_whitespace()) => frp_token = Some(t),
            _ => {
                bus.error("Invalid FRP configuration", "Enter your FRP token, or paste the launch command (e.g.  ./frpc -t TOKEN).");
                return;
            }
        }
    }

    let bind_host = if lan { "0.0.0.0" } else { "127.0.0.1" };
    match server::start_server(directory.clone(), bind_host, port, bus.clone()) {
        Ok(handle) => st.server = Some(handle),
        Err(e) => {
            bus.log(&format!("Start failed: port {port} is unavailable ({e})"), "err");
            let msg = format!("Cannot start the server on {bind_host}:{port}:\n{e}\n\nPlease try another port.");
            bus.error("Port unavailable", &msg);
            return;
        }
    }

    st.running = true;
    st.url = format!("http://127.0.0.1:{port}{url_path}");
    st.lan_on = lan;
    st.lan_url = if lan {
        st.lan_ips
            .first()
            .map(|ip| format!("http://{ip}:{port}{url_path}"))
            .unwrap_or_default()
    } else {
        String::new()
    };

    bus.log(&format!("Server started  {}", st.url), "ok");
    if lan {
        if !st.lan_url.is_empty() {
            bus.log(&format!("LAN address  {}", st.lan_url), "info");
        } else {
            bus.log("Listening on 0.0.0.0, but no LAN IP was detected", "warn");
        }
    }
    bus.log(&format!("Directory  {}", directory.display()), "muted");
    bus.emit(json!({
        "type": "started",
        "url": st.url,
        "lanUrl": st.lan_url,
        "lanOn": lan,
    }));

    if let Some(token) = frp_token {
        let Some(exe) = st.frp_bin.clone() else { return };
        bus.status("pending", "Starting FRP…");
        match frp::spawn_frpc(&exe, &token, bus.clone()) {
            Ok(h) => {
                st.frp_handle = Some(h);
                bus.log(&format!("FRP started  frpc -t {token}"), "info");
            }
            Err(e) => {
                bus.log(&format!("FRP failed to start: {e}"), "err");
                bus.status("failed", "Failed to start, see log");
                bus.error("FRP failed to start", &format!("Could not launch the FRP program:\n{e}"));
            }
        }
    }

    if auto_open {
        let url = st.url.clone();
        std::thread::spawn(move || win::open_external(&url));
    }
}

fn do_stop(st: &mut AppState, bus: &Bus) {
    if let Some(h) = st.frp_handle.take() {
        h.stop();
        bus.log("FRP stopped", "muted");
    }
    if let Some(srv) = st.server.take() {
        srv.stop();
        bus.log("Server stopped, port released", "muted");
    }
    st.running = false;
    st.url.clear();
    st.lan_url.clear();
    st.lan_on = false;
    bus.emit(json!({ "type": "stopped" }));
    if st.has_frp {
        bus.status("idle", "Idle");
    } else {
        bus.status("idle", "FRP files not detected");
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn lan_addresses() -> Vec<String> {
    let mut ips: Vec<String> = Vec::new();
    if let Ok(name) = std::env::var("COMPUTERNAME") {
        if let Ok(addrs) = (name.as_str(), 0u16).to_socket_addrs() {
            for a in addrs {
                if let IpAddr::V4(v4) = a.ip() {
                    if !v4.is_loopback() && !v4.is_link_local() && !v4.is_unspecified() {
                        let s = v4.to_string();
                        if !ips.contains(&s) {
                            ips.push(s);
                        }
                    }
                }
            }
        }
    }
    if ips.is_empty() {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect("8.8.8.8:80").is_ok() {
                if let Ok(local) = sock.local_addr() {
                    if let IpAddr::V4(v4) = local.ip() {
                        if !v4.is_loopback() && !v4.is_unspecified() {
                            ips.push(v4.to_string());
                        }
                    }
                }
            }
        }
    }
    ips.sort_by_key(|ip| {
        if ip.starts_with("192.168.") {
            0
        } else if ip.starts_with("10.") {
            1
        } else if ip.starts_with("172.") {
            2
        } else {
            3
        }
    });
    ips
}
