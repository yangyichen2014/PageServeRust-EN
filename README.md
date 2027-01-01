# PageServeRustInternationalEdition · Local HTML Preview Server

A lightweight Windows tool for previewing local HTML files: host any HTML file at `http://127.0.0.1:port` with one click, optionally expose it on your LAN (`192.168.x.x`), and map it to the public internet through FRP tunneling.

This is the **international (English) edition** of PageServeRust, built with **Rust + system WebView2**. The single-file exe is only about **0.66 MB**, needs no installer and no Python or other runtime.

![UI preview](assets/screenshot.jpg)

## Features

- **Local hosting**: pick any HTML file (or a whole directory) and a port (1–65535, default `8000`); optionally open the browser automatically after starting.
- **LAN access**: turn on "Allow LAN access" to listen on `0.0.0.0`. The app detects and shows your LAN IP (preferring `192.168.x.x`) and lets you copy the LAN URL with one click.
- **FRP tunneling**:
  - Automatically creates an `FRP` folder next to the exe on startup (leaves an existing folder untouched).
  - The FRP panel is always visible. If `frpc` is missing, it shows a hint and a GitHub download link; once detected, you can enter a token.
  - Enter a token directly, or paste a full launch command (e.g. `./frpc -t TOKEN`); the app extracts the token and runs `frpc -t <TOKEN>`.
  - frpc output is streamed into the access log, and the panel shows live status: "Starting FRP… → Logged in to server, establishing tunnel… → Connected, tunnel started", or the failure reason. The frpc process is terminated when you stop the server or close the window.
- **Access log**: records server startup, LAN address, directory, HTTP requests (colored by status code: green for OK, yellow for 4xx, red for errors) and frpc output. The log scrolls inside its card; the page height stays fixed.
- **Single-file exe**: `PageServeRustInternationalEdition.exe` (about 0.66 MB), double-click to run. UI and assets are compiled into the exe; nothing is extracted to temp folders.
- **Dark UI**: custom rounded controls in an embedded HTML/CSS/JS panel with a dark title bar.

## Quick start

### Option 1: Run the exe (recommended)

1. Download `PageServeRustInternationalEdition.exe` (release asset, about 0.66 MB) into any folder, e.g. next to your web pages.
2. Double-click it. On first launch an `FRP` folder is created next to the exe.
3. Click "Browse…" to select an HTML file to preview (if `index.html` is next to the exe, it is filled in automatically).
4. Adjust the port, enable "Allow LAN access" or configure FRP as needed.
5. Click "Start Server"; the browser opens the page automatically (you can turn off auto-open in the UI).

### Option 2: Build from source

Requires the Rust stable toolchain (edition 2024, target `x86_64-pc-windows-msvc`) and MSVC Build Tools:

```bat
cd rust
cargo build --release
:: Output: rust\target\release\PageServeRustInternationalEdition.exe
```

The UI is in English (`rust/ui/index.html`), and all program messages, status text and dialogs use English.

## FRP tunneling notes

1. Put the `frpc.exe` provided by your FRP service into the `FRP` folder next to the program (the `.exe` extension may be present or omitted). For official frp, download it from <https://github.com/fatedier/frp>.
2. Turn on the "Enable FRP tunnel" switch in the UI.
3. In the "Token or command" field, enter the access token from your provider's dashboard, or paste the full launch command, for example:

   ```text
   ./frpc -t 12345:xxxxxxxx
   ```

   The app extracts the token after `-t` and runs `frpc -t <TOKEN>`.

4. Click "Start Server":
   - The local server and the FRP tunnel start together (frpc runs with the `FRP` folder as its working directory, so configs like `frpc.toml` inside it apply).
   - The status bar and "Access Log" show frpc connection progress in real time.
   - Click "Stop Server" or close the window to terminate the frpc process automatically.

> Note: the FRP panel only launches `frpc` as a child process and displays its output. Server address, tunnel type, local port and remote port are configured in your FRP provider's dashboard. This repository does not include any frp binaries.

## Project layout

```text
.
├── rust/                                     # Rust source
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── build.rs                              # Embeds the exe icon at build time
│   ├── app.rc                                # Icon resource script
│   ├── src/
│   │   ├── main.rs                           # Window, WebView, IPC and app logic
│   │   ├── server.rs                         # Built-in static HTTP server
│   │   ├── frp.rs                            # frpc process management and status parsing
│   │   ├── win.rs                            # Win32 helpers (dialogs, clipboard, icon, dark title bar)
│   │   └── bus.rs                            # Rust → frontend event push
│   ├── ui/
│   │   └── index.html                        # Embedded control panel (English)
│   └── assets/
│       └── app.ico                           # App icon
├── index.html                                # Sample demo page (for testing the tool)
├── assets/
│   ├── app.ico                               # App icon
│   └── screenshot.jpg                        # UI screenshot
├── FRP/                                      # Created automatically at runtime; put your frpc.exe here
├── LICENSE                                   # MIT License
├── README.md
└── RELEASE_NOTES.md
```

## FAQ

- **Other devices on my LAN cannot open the page after enabling LAN access?** Windows Firewall may prompt on first listen on `0.0.0.0`; allow access for "Private networks".
- **FRP panel says "FRP files not detected"?** Put `frpc.exe` into the `FRP` folder next to the exe, then restart the app.
- **Port already in use?** The UI reports the port as unavailable; choose another port.
- **FRP cannot connect?** Check the `[frpc]` lines in the "Access Log", verify your token and the tunnel settings in your provider's dashboard (local address `127.0.0.1`, local port matching the port set in the UI).
- **A `PageServeRustInternationalEdition.exe.WebView2` folder appeared next to the exe?** That is WebView2's data cache; ignore it or delete it while the app is closed (it will be recreated on next launch).
- **Missing WebView2 error?** The app relies on the Microsoft Edge WebView2 Runtime included with Windows 10/11; if it is missing, install the Evergreen Runtime from [Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/).
- **Log area too small?** The log scrolls inside its card and auto-scrolls to the newest entry; you can also resize the window by dragging its edges.

## Notes

- This project is intended for local development and preview only; do not use it for unauthorized network access.
- Browser caching is disabled via response headers (`Cache-Control: no-store, must-revalidate`); refresh after editing your HTML to see changes.
- This is a separate edition from PageServeRust; both can coexist in different folders. The classic Chinese UI version is the `PageServeRust` edition.

## License

Licensed under the [MIT License](LICENSE), Copyright (c) 2026 yangyichen2014.

Rust dependencies (`tao`, `wry`, `windows-sys`, `serde_json`, `embed-resource`, etc.) are MIT / Apache-2.0 licensed and compatible with this project; no frp binaries are included in this repository.
