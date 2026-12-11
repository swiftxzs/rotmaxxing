<p align="center">
  <img src="assets/logo.png" alt="RotMaxxing" width="132">
</p>

<h1 align="center">RotMaxxing</h1>

<p align="center">
  Lightweight Windows desktop client for TikTok and Instagram with ad/tracker blocking,<br>
  downloads, picture in picture, and screen-time tracking.
</p>

<p align="center">
  <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi"><b>Download Installer (.msi)</b></a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe">Portable .exe</a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip">.zip</a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases">Releases</a><br>
  <sub>Windows 10/11 (64-bit) · ~3 MB portable exe · Per-user install (no admin required)</sub>
</p>

<p align="center">
  <img src="docs/settings.png" alt="RotMaxxing Settings" width="900">
</p>

## Features

- **Single window, bottom bar:** Switch between TikTok and Instagram from one compact bar that adapts to each site's theme colour. Includes a search/URL bar (`@username`, search, or links) and a *For you / Following* toggle.
- **Ad & tracker blocking:** Cancels ad networks, Meta/TikTok pixels, and analytics beacons at the WebView2 layer, strips ads from TikTok feed responses before they load, and hides/skips sponsored posts.
- **Optional feed filters:** Hide suggested posts, Reels tab, Explore (Instagram), LIVE, Shop (TikTok), engagement counts, or switch to grayscale.
- **Picture in picture (`Ctrl+Shift+P`):** Always-on-top PiP with play/pause, progress bar, seeking, 10-second skips, mute, next/previous post, and floating **Like** & **Save** overlay buttons on both TikTok and Instagram. On TikTok, PiP morphs smoothly at 60 fps (with DWM VSync window resizing) across aspect ratios and supports photo slideshows.
- **Auto next & Instagram audio:** Optional auto-advance when videos end. Instagram Reels and videos start unmuted unless you mute them.
- **Downloads (`Ctrl+D`):** In-page download buttons on posts plus link pasting in the Downloads tab. Videos use [yt-dlp](https://github.com/yt-dlp/yt-dlp) (auto-downloaded and SHA-256 verified on first use) with your session cookies; photos and carousels save at full resolution.
- **Screen time:** Live daily counter in the bottom bar, 7-day chart in Settings, and an optional daily limit with snooze.
- **Built-in updater:** Checks GitHub Releases via native WinHTTP on launch and every 6 hours, requires a matching SHA-256 digest before installing, and updates cleanly without PowerShell or `curl.exe`.

## Memory

RotMaxxing renders its own chrome (bottom bar, Settings, Downloads, dialogs) natively in Rust (`egui`) instead of a third WebView2 view, and uses Windows' built-in WebView2 runtime only for the two websites (~3 MB exe, ~1.6 MB zipped). Sites load lazily when opened and are managed via Settings:

- **Sleep background tab** (on): suspends the inactive site to 0% CPU and lets Windows reclaim RAM.
- **Close background tab after** (10 min): unloads the inactive renderer process (70–120 MB freed).
- **Low memory mode** (on): smaller Chromium caches (~80 MB less on TikTok).

An active PiP tab is never paused, suspended, or unloaded when you switch tabs.

## RotMaxxing vs Helium Browser

Measured on Windows 11 (fresh profiles, total working set across all child processes after 15 s settle) comparing TikTok and Instagram opened in **Helium 0.23.1.1** vs **RotMaxxing 0.3.1**:

| | Helium 0.23.1.1 (2 tabs) | RotMaxxing 0.3.1 |
| --- | --- | --- |
| **App size on disk** | ~428 MB (ships Chromium) | ~3.0 MB (uses system WebView2 + native Rust UI) |
| **RAM (total working set)** | ~1,705 MB (11 processes, both tabs loaded) | ~953 MB on TikTok (8 procs) / ~556 MB on Instagram (7 procs) |
| **Background tab** | Stays loaded in memory | Lazy-loaded, auto-paused, slept, and unloaded after 10 min |
| **Ad & sponsored blocking** | Built-in adblocker | WebView2 blocker + TikTok feed JSON ad stripping + sponsored skip/hide |
| **Picture in picture** | Standard browser PiP (TikTok shows `LIVE`, no pause/seek/photo support) | 60 fps aspect-ratio morphing, pause/progress/seek, photo posts, floating Like & Save |
| **Media downloads** | Needs external tools / extensions | Built-in per-post button & `Ctrl+D` (`yt-dlp` videos + full-res photos/carousels) |
| **Distraction & screen time** | General-purpose browser | Hide LIVE/Shop/Reels/Explore/counts, grayscale, 7-day chart & daily limit |
| **Instagram sound** | Videos start muted | Starts unmuted (remembers if you mute) |

*Helium is a great general-purpose privacy browser; RotMaxxing is built specifically for watching TikTok and Instagram with lower idle memory and site-specific controls.*

## Install

1. Run [RotMaxxing-x64.msi](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi) (installs per-user with Start menu and desktop shortcuts; uninstall from Windows *Installed apps*).
2. Or use the standalone [RotMaxxing.exe](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe) / [.zip](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip).

Builds are unsigned, so SmartScreen may prompt on first run (*More info → Run anyway*). You can verify the MSI with `Get-FileHash .\RotMaxxing-x64.msi` against the SHA-256 on the release page. Windows 10 users may need the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## Data & Privacy

RotMaxxing only connects to TikTok, Instagram, and GitHub (for updates and `yt-dlp`).

- Settings, screen time, download history: `%APPDATA%\RotMaxxing`
- WebView2 profile & sign-ins: `%LOCALAPPDATA%\RotMaxxing`
- Downloads: `Downloads\RotMaxxing` (configurable)

## Shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+1` / `2` / `3` | TikTok / Instagram / Downloads |
| `Ctrl+,` | Settings |
| `Ctrl+L` | Focus search / address bar |
| `Ctrl+D` | Download current post |
| `Ctrl+Shift+P` | Toggle picture in picture |
| `Alt+←` / `→` | Back / forward |
| `Ctrl+R` / `F5` | Reload |
| `Ctrl+=` / `-` / `0` | Zoom |
| `F11` | Full screen |

## Building

Requires [Rust](https://rustup.rs) (MSVC toolchain) on Windows:

```powershell
cargo build --release
```

Pass `--start=instagram` (or `tiktok`, `downloads`, `settings`) to override the startup tab.

To build the `.msi` installer (requires [WiX 5](https://wixtoolset.org/) with `WixToolset.UI.wixext` and `WixToolset.Util.wixext`):

```powershell
.\installer\build.ps1
```

### Structure

| Path | Role |
| --- | --- |
| `src/main.rs` | Window, `egui` event loop, WebView2 site views, tab lifecycle, screen time |
| `src/ui.rs` | Native Rust `egui` UI (bottom dock, Settings, Downloads, daily limit dialog) |
| `src/egui_gdi.rs` | Lightweight GDI software rasterizer + Win32 input/clipboard bridge for `egui` |
| `src/http.rs` | Native WinHTTP HTTPS client (no `curl.exe`) |
| `src/win.rs` | Win32/WebView2 bindings (blocker, suspend, fullscreen, PiP window sizing) |
| `src/pip_overlay.rs` | Layered Win32 Like/Save overlay attached to the PiP window |
| `src/platforms.rs` | Platform URLs, auth hosts, and ad/tracker blocklist |
| `src/downloads.rs` | Download queue (`yt-dlp` for videos, WinHTTP for photos) |
| `src/update.rs` | GitHub release checker, SHA-256 verified MSI download, and self-hosted Rust updater |
| `src/store.rs` | JSON persistence |
| `ui/site.js` | Script injected into TikTok and Instagram (filters, PiP mirror, Like/Save, downloads) |
| `installer/` | Per-user WiX `.msi` definition and build script |

## License

[MIT](LICENSE). Not affiliated with TikTok, ByteDance, Instagram, or Meta.
