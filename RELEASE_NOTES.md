# PageServeRustInternationalEdition v0.1.0 Release Notes

The first public release of the international (English) edition of PageServeRust: a lightweight Windows local HTML preview tool that hosts any HTML file at `http://127.0.0.1:port`, with optional LAN access and FRP tunneling.

Built with **Rust + system WebView2**. The single-file exe is only **0.66 MB**; no Python or other runtime is required.

## Download

| File | Description |
| --- | --- |
| `PageServeRustInternationalEdition.exe` | Single-file program, 674,304 bytes (about 0.66 MB), Windows x64, double-click to run |

- Requirements: Windows 10 / 11 (x64) with the Microsoft Edge WebView2 Runtime (usually preinstalled)
- SHA-256: `f915ddd5ca766089b94169f3d470b1a866bc314292f598ebf82555a5b783db01`

## Highlights

- **English interface**: every label, status message, dialog, log message and error prompt is in English. This edition is fully separate from the Chinese `PageServeRust` edition.
- **Local hosting**: custom HTML file (or directory) and port (1–65535, default `8000`), with optional auto-open in the browser.
- **LAN access**: listens on `0.0.0.0`, detects and displays your LAN IP, and copies the LAN URL with one click.
- **FRP tunneling**:
  - Creates the `FRP` folder next to the exe on startup if missing (never modifies an existing one).
  - Always-visible FRP panel with a download hint when `frpc` is absent.
  - Accepts a bare token or a pasted launch command (e.g. `./frpc -t TOKEN`), and runs `frpc -t <TOKEN>`.
  - Live status (Starting FRP… → Logged in to server, establishing tunnel… → Connected, tunnel started) and `[frpc]` log lines; stops frpc when the server stops or the window closes.
- **Access log**: records startup info, LAN address, directory, HTTP requests (colored by status code) and frpc output; scrolls inside its card while the window height adapts to the screen.
- **Dark UI**: embedded HTML/CSS/JS control panel, embedded app icon (shown in Explorer), dark title bar, native file dialog and clipboard copy.
- **Sample page**: an English `index.html` demo page is included for quick verification.

## Differences from the classic edition

- Program name and window/UI title: `PageServeRustInternationalEdition`.
- UI, logs, status messages, dialogs and the file picker are all in English (`Segoe UI` font stack).
- Binary is `PageServeRustInternationalEdition.exe` and its WebView2 cache folder is `PageServeRustInternationalEdition.exe.WebView2`; it can be installed side by side with the Chinese edition without sharing files.

## Migration / first run

1. Put `PageServeRustInternationalEdition.exe` into any folder (e.g. where your web pages are) and double-click it. An `FRP` folder is created on first run.
2. If you use FRP, copy your `frpc.exe` (and optional `frpc.toml`) into the `FRP` folder next to the exe, then restart the app.
3. Choose your HTML file, port, and options, then click "Start Server".

## Usage tips

1. The tokens are not saved; re-enter your FRP token each time you start the app.
2. If `index.html` exists next to the exe it is filled in automatically; otherwise click "Browse…".
3. First time listening on `0.0.0.0` may trigger a Windows Firewall prompt; allow "Private networks".

## Notes and known limitations

- Windows x64 only (uses WebView2 for rendering the UI).
- The app only serves static files and launches `frpc`; FRP server/tunnel configuration is done in your provider's dashboard.
- No frp binaries are bundled; download and use them under their own license.
- First run creates `PageServeRustInternationalEdition.exe.WebView2` next to the exe; it is a cache folder and can be ignored or deleted when the app is closed.
- For local development and preview only; do not use it for unauthorized network access.
