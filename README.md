<p align="center">
  <img src="assets/logo.png" alt="RotMaxxing" width="120">
</p>

<h1 align="center">RotMaxxing</h1>

<p align="center">
  TikTok and Instagram in one lightweight Windows app.<br>
  Native Rust UI · Ad &amp; tracker blocking · Picture in picture · Downloads · Screen time
</p>

<p align="center">
  <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi"><b>Download Installer (.msi)</b></a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe">Portable .exe</a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip">.zip</a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases">All Releases</a><br>
  <sub>Windows 10 / 11 (64-bit) · ~1.5 MB portable exe · Per-user install, no admin needed</sub>
</p>

<p align="center">
  <img src="docs/settings.png" alt="RotMaxxing Settings" width="900">
</p>

## Highlights

- **Native Windows UI:** Pure-Rust `egui` chrome with Windows' built-in Segoe UI font, forced dark titlebar, single-instance locking, optional **Minimize to system tray**, **Always-on-top** (`Ctrl+Shift+T`), and **Split view** (`Ctrl+Shift+V`) to view TikTok and Instagram side-by-side.
- **Ad & tracker blocking:** Blocks ad networks, Meta/TikTok pixels, and telemetry at the WebView2 layer, strips ads from TikTok feed responses before they load, hides/skips sponsored posts, and supports custom **muted keywords / hashtags**.
- **Picture in picture (`Ctrl+Shift+P`):** Always-on-top PiP with play/pause, progress bar, seeking, 10 s skips, mute, next/previous post, mouse-wheel volume, optional **global PiP hotkeys** (`Ctrl+Alt+←/→/P/L`), and floating **Like**, **Save**, & **Download** buttons on both sites. On TikTok, PiP morphs smoothly at 60 fps across aspect ratios (DWM VSync) and supports photo slideshows.
- **Playback & viewing tools:** `1× / 1.5× / 2×` speed toggle + **hold Space for 2×**, per-site **volume cap & memory**, **Clean view** (`Ctrl+Shift+H` to hide on-video overlays), **full-res video frame grab** (`Ctrl+Shift+S`), **clean link copy** (`Ctrl+Shift+C`), optional **auto next**, and Instagram auto-unmute.
- **Downloads & history (`Ctrl+D`):** Per-post download buttons, link pasting with **Audio-only (MP3)** option, full-resolution photos/carousels, and a local **Recently watched** history (last 50 posts). Videos use [yt-dlp](https://github.com/yt-dlp/yt-dlp) (auto-downloaded and SHA-256 verified on first use) with your session cookies.
- **Screen time & focus:** Daily counter in the bottom bar, 7-day chart, daily time limit, **scheduled quiet hours**, pause/mute on window blur, and optional filters (hide Reels, Explore, suggested posts, LIVE, Shop, engagement counts, grayscale).
- **Power-user extras:** Multi-account `--profile=<name>`, one-click **Clear WebView2 cache** (keeps sign-ins), Settings/usage **Export & Import**, `%APPDATA%\RotMaxxing\custom.css`, custom proxy & GPU toggle, optional **Clipboard link watcher**, and optional **Discord Rich Presence**.
- **Built-in updater:** Checks GitHub Releases via native WinHTTP, enforces a matching SHA-256 digest before installing, and updates cleanly without PowerShell or `curl.exe`.

## Memory & Privacy

RotMaxxing renders its own UI natively in Rust and only uses Windows' built-in WebView2 runtime for the two websites (~1.5 MB exe).

- **Lazy tabs & background cleanup:** Sites load on demand; inactive tabs pause, sleep (0% CPU), and unload after 10 minutes (2 minutes on laptop battery with Battery Saver on) — never interrupting an active PiP tab.
- **Local data only:** Connects only to TikTok, Instagram, and GitHub (updates & `yt-dlp`).
  - Settings, usage, watch history, `custom.css`: `%APPDATA%\RotMaxxing`
  - WebView2 profile & sign-ins: `%LOCALAPPDATA%\RotMaxxing`
  - Downloads & frame grabs: `Downloads\RotMaxxing` (configurable)

## Install

- **Installer:** Run [RotMaxxing-x64.msi](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi) for Start menu and desktop shortcuts (per-user; uninstall via Windows *Installed apps*).
- **Portable:** Run [RotMaxxing.exe](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe) or extract [RotMaxxing-windows-x64.zip](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip).

Builds are unsigned, so SmartScreen may prompt on first run (*More info → Run anyway*). You can verify the MSI with `Get-FileHash .\RotMaxxing-x64.msi` against the SHA-256 on the release page. Windows 10 users may need the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## Keyboard Shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+1` / `2` / `3` / `,` | TikTok / Instagram / Downloads / Settings |
| `Ctrl+L` | Focus address / search bar |
| `Ctrl+D` | Download current post |
| `Ctrl+Shift+P` | Toggle picture in picture |
| `Ctrl+Shift+T` | Toggle always on top |
| `Ctrl+Shift+V` | Toggle split view (TikTok + Instagram) |
| `Ctrl+Shift+C` | Copy clean post link (tracking stripped) |
| `Ctrl+Shift+S` | Grab full-res video frame (PNG) |
| `Ctrl+Shift+H` | Toggle clean view (hide video overlays) |
| `Hold Space` | 2× playback speed while held |
| `Alt+←` / `→` | Back / forward |
| `Ctrl+R` / `F5` | Reload |
| `F11` | Full screen |

## Building from Source

Requires [Rust](https://rustup.rs) (MSVC toolchain) on Windows:

```powershell
cargo build --release
```

CLI flags: `--start=tiktok|instagram|downloads|settings`, `--profile=<name>`.

To build the per-user `.msi` (requires [WiX 5](https://wixtoolset.org/) with `WixToolset.UI.wixext` and `WixToolset.Util.wixext`):

```powershell
.\installer\build.ps1
```

### Architecture

| Path | Role |
| --- | --- |
| `src/main.rs` | Window, `egui` event loop, WebView2 views, split view, tab lifecycle, screen time |
| `src/ui.rs` | Native Rust `egui` UI (bottom dock, Settings, Downloads, History, daily limit dialog) |
| `src/egui_gdi.rs` | Software GDI rasterizer, Segoe UI loader, and Win32 input/clipboard bridge |
| `src/ipc.rs` | Typed, size-bounded IPC message parser and validator for site scripts |
| `src/pip_overlay.rs` | Layered Win32 Like/Save/Download overlay with synchronous move tracking & wheel volume |
| `src/win.rs` | Win32 & WebView2 bindings (blocker, dark titlebar, tray, global hotkeys, DWM-VSync PiP) |
| `src/http.rs` | Native WinHTTP HTTPS client (HTTPS-only redirects) |
| `src/downloads.rs` | Download queue (`yt-dlp` video/MP3, WinHTTP photos, zero-wiped temp cookies) |
| `src/update.rs` | GitHub release check, SHA-256 verified MSI download, and native `--finish-update` runner |
| `src/discord.rs` | Optional pure-Rust Discord Rich Presence over local IPC pipe |
| `src/platforms.rs` | Site URLs, auth hosts, and ad/tracker blocklist |
| `src/store.rs` | JSON persistence |
| `ui/common.js` | Shared page-script runtime (filters, keywords, PiP mirror, speed, volume, frame grab) |
| `ui/tiktok.js` | TikTok-specific DOM adapter (feed filtering, photo-post PiP, Like/Save, skip) |
| `ui/instagram.js` | Instagram-specific DOM adapter (feed filtering, Reels/carousel download, Like/Save) |
| `installer/` | WiX `.msi` definition and build script |

## License

[MIT](LICENSE). Not affiliated with TikTok, ByteDance, Instagram, or Meta.
