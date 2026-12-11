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
  <sub>Windows 10 / 11 (64-bit) · ~3 MB portable exe · Per-user install, no admin needed</sub>
</p>

<p align="center">
  <img src="docs/settings.png" alt="RotMaxxing Settings" width="900">
</p>

## Highlights

- **One window, minimal chrome:** Switch between TikTok and Instagram from a single 40 px bottom bar that adapts to each site's theme colour, with a search/URL bar (`@username`, search, or links) and a *For you / Following* switch.
- **Ad & tracker blocking:** Blocks ad networks, Meta/TikTok pixels, and telemetry at the WebView2 layer, strips ads out of TikTok feed responses before they load, and hides/skips sponsored posts.
- **Focus filters & screen time:** Optionally hide Reels, Explore, suggested posts, LIVE, Shop, or engagement counts, switch to grayscale, track daily usage with a 7-day chart, and set a daily time limit.
- **Picture in picture (`Ctrl+Shift+P`):** Always-on-top PiP with play/pause, progress bar, seeking, 10 s skips, mute, next/previous post, and floating **Like** & **Save** buttons on both sites. On TikTok, PiP morphs smoothly at 60 fps across aspect ratios (DWM VSync) and supports photo slideshows.
- **Built-in downloads (`Ctrl+D`):** Per-post download button plus link pasting in Downloads. Videos use [yt-dlp](https://github.com/yt-dlp/yt-dlp) (auto-downloaded and SHA-256 verified on first use) with your session cookies; photos and carousels save at full resolution.
- **Auto next & Instagram audio:** Optional auto-advance when a video finishes. Instagram Reels and videos start unmuted unless you mute them.
- **Built-in updater:** Checks GitHub Releases via native WinHTTP, enforces a matching SHA-256 digest before installing, and updates cleanly without PowerShell or `curl.exe`.

## Memory & Privacy

RotMaxxing renders its own UI (bottom bar, Settings, Downloads, dialogs) natively in Rust with `egui` and only uses Windows' built-in WebView2 runtime for the two websites.

- **Lazy tabs:** Sites don't load until you open them.
- **Automatic background cleanup:** Inactive tabs pause, sleep (0% CPU), and unload after 10 minutes by default — unless that tab owns an active PiP window.
- **Low memory mode:** Enables smaller Chromium caches on launch.
- **Local data only:** Connects only to TikTok, Instagram, and GitHub (updates & `yt-dlp`).
  - Settings, usage, download history: `%APPDATA%\RotMaxxing`
  - WebView2 profile & sign-ins: `%LOCALAPPDATA%\RotMaxxing`
  - Downloads: `Downloads\RotMaxxing` (configurable)

## Install

- **Installer:** Run [RotMaxxing-x64.msi](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi) for Start menu and desktop shortcuts (per-user; uninstall via Windows *Installed apps*).
- **Portable:** Run [RotMaxxing.exe](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe) or extract [RotMaxxing-windows-x64.zip](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip).

Builds are unsigned, so SmartScreen may prompt on first run (*More info → Run anyway*). You can verify the MSI with `Get-FileHash .\RotMaxxing-x64.msi` against the SHA-256 on the release page. Windows 10 users may need the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## Keyboard Shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+1` / `2` / `3` | TikTok / Instagram / Downloads |
| `Ctrl+,` | Settings |
| `Ctrl+L` | Focus address / search bar |
| `Ctrl+D` | Download current post |
| `Ctrl+Shift+P` | Toggle picture in picture |
| `Alt+←` / `→` | Back / forward |
| `Ctrl+R` / `F5` | Reload |
| `Ctrl+=` / `-` / `0` | Zoom |
| `F11` | Full screen |

## Building from Source

Requires [Rust](https://rustup.rs) (MSVC toolchain) on Windows:

```powershell
cargo build --release
```

Pass `--start=tiktok`, `--start=instagram`, `--start=downloads`, or `--start=settings` to override the startup page.

To build the per-user `.msi` (requires [WiX 5](https://wixtoolset.org/) with `WixToolset.UI.wixext` and `WixToolset.Util.wixext`):

```powershell
.\installer\build.ps1
```

### Architecture

| Path | Role |
| --- | --- |
| `src/main.rs` | Window, `egui` event loop, WebView2 site views, tab lifecycle, screen time |
| `src/ui.rs` | Native Rust `egui` UI (bottom dock, Settings, Downloads, daily limit dialog) |
| `src/egui_gdi.rs` | Software GDI rasterizer and Win32 input/clipboard bridge for `egui` |
| `src/pip_overlay.rs` | Layered Win32 Like/Save overlay pinned to the PiP window |
| `src/win.rs` | Win32 & WebView2 bindings (blocker, suspend, fullscreen, DWM-VSync PiP sizing) |
| `src/http.rs` | Native WinHTTP HTTPS client (HTTPS-only redirects) |
| `src/downloads.rs` | Download queue (`yt-dlp` for videos, WinHTTP for photos) |
| `src/update.rs` | GitHub release check, SHA-256 verified MSI download, and native `--finish-update` runner |
| `src/platforms.rs` | Site URLs, auth hosts, and ad/tracker blocklist |
| `src/store.rs` | JSON persistence |
| `ui/site.js` | Injected page script (feed filters, ad stripping, PiP mirror, Like/Save, download buttons) |
| `installer/` | WiX `.msi` definition and build script |

## License

[MIT](LICENSE). Not affiliated with TikTok, ByteDance, Instagram, or Meta.
