<p align="center">
  <img src="assets/logo.png" alt="RotMaxxing" width="120">
</p>

<h1 align="center">RotMaxxing</h1>

<p align="center">
  TikTok and Instagram in one lightweight Windows desktop app.<br>
  Native Rust UI · Ad &amp; tracker blocking · Picture in picture · Downloads · Screen time
</p>

<p align="center">
  <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi"><b>Download Installer (.msi)</b></a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe">Portable .exe</a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip">.zip</a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases">All Releases</a><br>
  <sub>Windows 10 / 11 (64-bit) · ~1.8 MB portable exe · Per-user install, no admin needed</sub>
</p>

<p align="center">
  <img src="docs/settings.png" alt="RotMaxxing Settings" width="900">
</p>

---

## Features

### Native Desktop Shell & Navigation
- **Pure-Rust UI:** The bottom dock, Settings, Downloads, Watch History, and daily-limit dialog are rendered natively in Rust with `egui` + GDI using Windows' built-in **Segoe UI** font (no Electron, no extra WebView for chrome).
- **Windows integration:** Forced dark titlebar, dynamic bottom-bar tint matching the active page, single-instance window locking (re-launching focuses the existing window), unified taskbar AppUserModelID across the main and PiP windows, and automatic window size/position/maximize persistence.
- **Split View (`Ctrl+Shift+V`):** View TikTok and Instagram side-by-side in a single window.
- **Always on Top (`Ctrl+Shift+T`):** Pin the main window above other applications.
- **Minimize to System Tray:** Optionally hide the window to the Windows notification area when minimized; click the tray icon to restore.
- **Smart Address & Search Bar (`Ctrl+L`):**
  - Paste any TikTok or Instagram URL to open it directly in the matching tab.
  - Type `@username` to jump straight to that profile on the active platform.
  - Type any search query to search the active platform.
  - Cross-platform links route automatically to the right tab; external links open in your default browser; OAuth sign-in pop-ups (Google, Apple, Facebook, X/Twitter) are permitted cleanly.

### Picture in Picture (PiP)
- **Full playback controls (`Ctrl+Shift+P`):** Always-on-top PiP on both TikTok and Instagram with play/pause, progress bar, seeking, 10-second forward/back skips, mute sync, and next/previous post navigation.
- **Decluttered floating action pill:** A single compact `30 px`-tall translucent horizontal pill (**Like**, **Save**, **Download**, and **Volume**) sits neatly below the PiP titlebar — never overlapping the center controls, progress bar, or bottom buttons — and tracks the PiP window smoothly via `SetWindowPos`.
- **Effortless PiP skipping:** Scroll the **mouse wheel** (down = next, up = previous) or click your mouse's **Forward / Back side buttons** anywhere over the PiP window to skip videos without hunting for tiny buttons.
- **Inline PiP volume slider & scroll wheel:** Click the speaker icon to mute/unmute, hover it to expand an inline **0–100% horizontal volume slider** inside the same pill (click or drag to adjust), or scroll over the speaker/slider to adjust volume.
- **Smooth aspect-ratio morphing & photo PiP (TikTok):** When skipping between videos of different aspect ratios, TikTok PiP morphs smoothly at 60 fps and settles with a DWM-VSync spring resize animation. TikTok photo-post slideshows also work in PiP.
- **Optional global PiP hotkeys:** Control playback, skip posts, or like from anywhere in Windows (`Ctrl+Alt+←`, `Ctrl+Alt+→`, `Ctrl+Alt+P`, `Ctrl+Alt+L`).
- **Protected background playback:** An active PiP tab is never paused, suspended, or unloaded when switching tabs or minimizing the main window.

### Playback, Viewing & Capture Tools
- **Playback speed:** Cycle `1× / 1.5× / 2×` from the bottom dock, or **hold `Space`** for temporary `2×` speed while watching.
- **Volume cap & per-site memory:** Remembers your preferred volume per site and enforces a configurable maximum volume cap (`10%–100%`) so loud videos never blast your speakers.
- **Clean View (`Ctrl+Shift+H`):** Hides on-video UI overlays (captions, sidebars, buttons) for distraction-free viewing.
- **Full-Resolution Frame Grab (`Ctrl+Shift+S`):** Captures the current video frame at native resolution and saves it as a lossless PNG (`frame-<site>-<timestamp>.png`) in your downloads folder.
- **Clean Link Copy (`Ctrl+Shift+C`):** Copies the current post URL to the clipboard with tracking query parameters and fragments stripped.
- **Auto-Advance & Auto-Unmute:** Optional auto-advance to the next video when playback ends, plus automatic unmuting on Instagram.

### Ad, Tracker & Feed Filtering
- **Network-level ad & tracker blocker:** Cancels requests at the WebView2 layer to ad networks (DoubleClick, Google Ads, Criteo, Taboola, Outbrain, etc.), Meta/TikTok pixels, numbered/regional TikTok telemetry hosts (`mcs`, `mon`, `log`), and Instagram client logging/beacon endpoints. Displays a live blocked-request counter in the dock.
- **Feed-level ad stripping:** Scrubs sponsored items from TikTok JSON feed responses before they render, and hides/skips sponsored posts in the DOM on both platforms.
- **Muted Keywords & Hashtags:** Enter comma-separated words or hashtags in Settings to automatically hide or skip matching posts.
- **Optional distraction filters:**
  - Hide Sponsored posts *(on by default)*
  - Hide Suggested / Recommended posts *(on by default)*
  - Hide TikTok Shop *(on by default)*
  - Hide Reels tab
  - Hide Explore
  - Hide LIVE streams
  - Hide engagement counts (likes, comments, shares)
  - Grayscale mode

### Downloads & Watch History
- **In-page & shortcut downloads (`Ctrl+D`):** Adds a Download button to posts, Reels, and carousels, or press `Ctrl+D` to grab the post currently on screen.
- **Link pasting & Audio-only (MP3):** Paste any TikTok or Instagram link in the Downloads tab to download video or extract **MP3 audio**.
- **Full-resolution photos & carousels:** Downloads single photos and multi-image carousels directly via native WinHTTP (since `yt-dlp` does not fetch photo posts).
- **Automatic `yt-dlp` management:** Videos and MP3s use [yt-dlp](https://github.com/yt-dlp/yt-dlp), automatically downloaded from GitHub and SHA-256 verified on first use (or configure a custom `yt-dlp.exe` path in Settings).
- **Session cookie handoff (hardened):** Passes signed-in cookies to `yt-dlp` for private or age-gated posts using temporary `cookies-*.txt` files that are overwritten with zeroes before deletion on finish and swept on both startup and clean shutdown.
- **Download queue:** Runs up to 2 downloads in parallel with live percentage, speed, ETA, cancel, retry, clear-finished, and **Show in Folder** actions.
- **Recently Watched history:** Keeps a local list of your last 50 visited TikTok/Instagram posts in the Downloads/History view so you can jump back to a post with one click, plus one-click history clearing.

### Screen Time & Focus
- **Live daily counter & 7-day chart:** Tracks active foreground time per platform (stored locally for 60 days) with a live timer in the bottom dock and a 7-day stacked breakdown in Settings.
- **Daily time limit:** Set a daily minute limit; when reached, RotMaxxing pauses all media and shows a break dialog with snooze or close options.
- **Scheduled Quiet Hours:** Set a `Start` and `End` time (`HH:MM`, 24-hour format — supports midnight wraparound such as `23:00` to `07:00`) to automatically pause and block feeds during focus or sleep hours.
- **Start page & focus behavior:**
  - Choose startup platform (TikTok or Instagram) and startup feed (**Home / For You** or **Following**) per site.
  - **Pause on tab switch** *(on by default)*.
  - **Pause on window blur** and **Mute on window blur** (auto-unmutes when refocused).

### Memory, Battery & Performance
- **Single shared WebView2 process:** Only the two websites use WebView2; the app chrome is native Rust.
- **Lazy tab loading:** Only your chosen startup site loads at launch; the other tab initializes when first opened (or in Split View).
- **Hidden-tab sleep & auto-unload:** Inactive tabs drop to low memory usage, suspend after 1.5 s (0% CPU), and automatically unload after a configurable idle timeout (default **10 minutes**; optional immediate unload on switch).
- **Battery Saver:** On laptop battery, idle hidden tabs unload after **2 minutes** instead of 10.
- **Chromium flags & cache cleanup:**
  - Toggle Chromium low-memory mode (`--enable-low-end-device-mode`, on by default).
  - Toggle GPU hardware acceleration (`--disable-gpu`) for older drivers or remote desktops.
  - One-click **Clear WebView2 Cache** removes `Cache`, `Code Cache`, `GPUCache`, and `Dawn*` caches while keeping your sign-in cookies intact.

### Power-User & Customization
- **Multi-account profiles:** Launch isolated sessions with `--profile=<name>` (each profile gets its own WebView2 data directory and single-instance lock).
- **Custom CSS:** Edit `%APPDATA%\RotMaxxing\custom.css` (one-click open from Settings) to inject your own styles into TikTok and Instagram.
- **Backup & Restore:** Export and import your Settings and screen-time usage as JSON.
- **Custom Proxy:** Route WebView2 traffic through a custom proxy (`http://host:port` or `socks5://host:port`).
- **Clipboard Link Watcher:** Optional zero-allocation clipboard monitor that notifies you whenever you copy a TikTok or Instagram post link.
- **Discord Rich Presence:** Optional pure-Rust Discord IPC integration showing which platform you are browsing.
- **Per-site Sign Out:** Clear cookies for TikTok or Instagram individually without wiping the other account.

### Security & Auto-Updater
- **Bounded IPC boundary:** All messages from injected page scripts pass through a dedicated validator (`src/ipc.rs`) with a 16 MiB payload cap and strict allowlists for keys, URLs, RGB colors, and download media URLs.
- **Native WinHTTP client:** All app HTTP traffic (GitHub Releases, `yt-dlp`, photo downloads) uses Windows WinHTTP with HTTPS-only redirects — no `curl.exe` or PowerShell.
- **Fail-closed auto-updater:** Checks GitHub Releases on launch and every 6 hours (or manually in Settings). Before installing, it verifies the MSI OLE header, exact file size, and SHA-256 digest against GitHub's release metadata, then hands off to a self-hosted Rust `--finish-update` helper to run `msiexec` and relaunch.

---

## Install

- **Installer (recommended):** Download and run [RotMaxxing-x64.msi](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi). Installs per-user under `%LOCALAPPDATA%\Programs\RotMaxxing` with Start menu and desktop shortcuts, supports in-app updates, and uninstalls cleanly from Windows *Installed apps*.
- **Portable:** Download [RotMaxxing.exe](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe) or extract [RotMaxxing-windows-x64.zip](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip).

> **Note:** Releases are currently unsigned, so Windows SmartScreen may prompt on first run (*More info → Run anyway*). You can verify the installer against the SHA-256 digest listed on the GitHub release page:
> ```powershell
> Get-FileHash .\RotMaxxing-x64.msi -Algorithm SHA256
> ```
> Windows 11 includes WebView2 out of the box; Windows 10 users may need the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

---

## Keyboard Shortcuts

### In-App Shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+1` / `Ctrl+2` | Switch to TikTok / Instagram |
| `Ctrl+3` | Open Downloads & Watch History |
| `Ctrl+,` | Open Settings |
| `Ctrl+L` | Focus address / search bar |
| `Ctrl+D` | Download current post |
| `Ctrl+Shift+P` | Toggle Picture in Picture |
| `Ctrl+Shift+T` | Toggle Always on Top |
| `Ctrl+Shift+V` | Toggle Split View (TikTok + Instagram) |
| `Ctrl+Shift+C` | Copy clean post link (tracking stripped) |
| `Ctrl+Shift+S` | Grab full-resolution video frame (PNG) |
| `Ctrl+Shift+H` | Toggle Clean View (hide video overlays) |
| `Hold Space` | 2× playback speed while held |
| `Alt+←` / `Alt+→` | Back / Forward |
| `Ctrl+R` / `F5` | Reload current tab |
| `F11` | Toggle Full Screen |

### Global PiP Hotkeys *(optional — enable in Settings)*

| Keys | Action |
| --- | --- |
| `Ctrl+Alt+→` | Next post |
| `Ctrl+Alt+←` | Previous post |
| `Ctrl+Alt+P` | Play / Pause |
| `Ctrl+Alt+L` | Like current post |

---

## CLI Flags & Environment Variables

| Option | Description |
| --- | --- |
| `--start=<page>` | Launch directly into `tiktok`, `instagram`, `downloads`, or `settings` |
| `--profile=<name>` | Use an isolated WebView2 profile (`WebView2-<name>`) and separate instance lock |
| `ROTMAXXING_MULTI_INSTANCE=1` | Allow launching multiple windows using the same profile |
| `ROTMAXXING_EXTRA_ARGS="..."` | Append extra Chromium flags to WebView2 |

---

## Data Storage & Privacy

RotMaxxing does not run any analytics, telemetry, or third-party servers. It only connects to:
- **TikTok** and **Instagram** (and their OAuth sign-in providers when signing in)
- **GitHub** (for optional update checks and downloading `yt-dlp`)

All data stays local on your PC:
- **Settings, screen time, watch history, download list, `custom.css`:** `%APPDATA%\RotMaxxing`
- **WebView2 profile, cookies, cached `yt-dlp.exe`, temp files:** `%LOCALAPPDATA%\RotMaxxing`
- **Downloads & frame grabs:** `%USERPROFILE%\Downloads\RotMaxxing` *(configurable in Settings)*

---

## Building from Source

Requires [Rust](https://rustup.rs) (MSVC toolchain) on Windows 10/11:

```powershell
# Release build
cargo build --release

# Run offline unit tests
cargo test --release
```

To build the per-user `.msi` installer (requires [WiX 5](https://wixtoolset.org/) with `WixToolset.UI.wixext` and `WixToolset.Util.wixext`):

```powershell
.\installer\build.ps1
```

### Architecture

| Path | Role |
| --- | --- |
| `src/main.rs` | Window, `egui` event loop, WebView2 views, split view, tab lifecycle, screen time & quiet hours |
| `src/ui.rs` | Native Rust `egui` UI (bottom dock, Settings, Downloads, History, daily-limit dialog) |
| `src/egui_gdi.rs` | Software GDI rasterizer, Segoe UI font loader, and Win32 input/clipboard bridge |
| `src/ipc.rs` | Typed, size-bounded IPC message parser and validator for site scripts |
| `src/pip_overlay.rs` | Layered Win32 Like/Save/Download overlay with synchronous move tracking & wheel volume |
| `src/win.rs` | Win32 & WebView2 bindings (blocker, dark titlebar, tray, global hotkeys, DWM-VSync PiP) |
| `src/http.rs` | Native WinHTTP HTTPS client (HTTPS-only redirects) |
| `src/downloads.rs` | Download queue (`yt-dlp` video/MP3, WinHTTP photos, zero-wiped temp cookies) |
| `src/update.rs` | GitHub release check, fail-closed SHA-256 MSI verification, and native `--finish-update` runner |
| `src/discord.rs` | Optional pure-Rust Discord Rich Presence over local IPC pipe |
| `src/platforms.rs` | Site URLs, OAuth hosts, post/media URL matchers, and ad/tracker blocklist |
| `src/store.rs` | Atomic JSON persistence and defaults |
| `ui/common.js` | Shared page-script runtime (filters, keywords, PiP mirror, speed, volume, frame grab, clean view) |
| `ui/tiktok.js` | TikTok-specific DOM adapter (JSON ad scrubbing, photo-post PiP, Like/Save, skip) |
| `ui/instagram.js` | Instagram-specific DOM adapter (feed filtering, Reels/carousel download, auto-unmute, Like/Save) |
| `installer/` | WiX 5 `.msi` definition and build script |

---

## License

[MIT](LICENSE). Not affiliated with TikTok, ByteDance, Instagram, or Meta.
