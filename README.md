<div align="center">
  <img src="assets/logo.png" alt="RotMaxxing" width="112">

  <h1>RotMaxxing</h1>

  <p><strong>TikTok and Instagram in one ultra-light Windows desktop app.</strong><br>
  Pure-Rust native UI · Ad &amp; tracker blocking · Upgraded Picture in Picture · Downloads · Screen time</p>

  <p>
    <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest"><img src="https://img.shields.io/github/v/release/swiftxzs/rotmaxxing?style=for-the-badge&color=18181b&labelColor=27272a" alt="Latest release"></a>
    <a href="https://github.com/swiftxzs/rotmaxxing/releases"><img src="https://img.shields.io/github/downloads/swiftxzs/rotmaxxing/total?style=for-the-badge&color=18181b&labelColor=27272a" alt="Downloads"></a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-18181b?style=for-the-badge&labelColor=27272a" alt="Windows 10 / 11 x64">
    <img src="https://img.shields.io/badge/Rust-Native%20UI-18181b?style=for-the-badge&labelColor=27272a" alt="Built with Rust">
    <a href="LICENSE"><img src="https://img.shields.io/github/license/swiftxzs/rotmaxxing?style=for-the-badge&color=18181b&labelColor=27272a" alt="MIT License"></a>
  </p>

  <p>
    <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi">
      <img src="https://img.shields.io/badge/Download_Installer_(.msi)-Recommended-22d3ee?style=for-the-badge&labelColor=0b0c10" alt="Download Installer (.msi)">
    </a>
    <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe">
      <img src="https://img.shields.io/badge/Portable_.exe-~1.9_MB-27272a?style=for-the-badge&labelColor=18181b" alt="Portable .exe">
    </a>
    <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip">
      <img src="https://img.shields.io/badge/Portable_.zip-~960_KB-27272a?style=for-the-badge&labelColor=18181b" alt="Portable .zip">
    </a>
  </p>

  <p>
    <a href="#features">Features</a> ·
    <a href="#screenshots">Screenshots</a> ·
    <a href="#install">Install</a> ·
    <a href="#keyboard-shortcuts">Shortcuts</a> ·
    <a href="#privacy--storage">Privacy</a> ·
    <a href="#building-from-source">Build</a>
  </p>

  <br>
  <img src="docs/settings.png" alt="RotMaxxing Settings" width="900">
</div>

---

## Why RotMaxxing

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Native Rust Shell (~1.9 MB)</h3>
      No Electron, no bundled Chromium, and no extra WebView for the UI. The Studio Obsidian dock, categorized Settings with live search, Downloads, Screen Time, and dialogs are drawn natively in Rust with <code>egui</code> + GDI using Windows' built-in Segoe UI SemiBold and Consolas fonts.
    </td>
    <td width="50%" valign="top">
      <h3>Upgraded Picture in Picture</h3>
      Compact <code>30 px</code> floating glass pill (<b>Like · Save · Download · Volume</b>) with an inline 0–100% volume slider, scroll-wheel &amp; mouse side-button skipping, frame-paced TikTok PiP mirror, calm aspect-ratio transitions, optional locked PiP size, and TikTok photo-slideshow PiP.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Network + Feed Ad Blocking</h3>
      Cancels ad networks, Meta/TikTok pixels, and regional telemetry at the WebView2 layer, scrubs sponsored items out of TikTok feed JSON before they render, and filters out your custom muted keywords &amp; hashtags.
    </td>
    <td width="50%" valign="top">
      <h3>Zero-CPU Background Tabs</h3>
      Sites load lazily on demand. Inactive tabs drop to low memory, suspend to <b>0% CPU</b> after 1.5 s, and auto-unload after 10 minutes (2 minutes on laptop battery) — with dock-only framebuffer rendering that minimizes RAM while browsing.
    </td>
  </tr>
</table>

---

## Screenshots

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screentime.png" alt="Screen Time 7-day stacked chart and daily limits" width="440"><br>
      <sub><b>Screen Time</b> — 7-day TikTok &amp; Instagram breakdown with daily limit threshold</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/downloads.png" alt="Downloads queue with filter tabs and history" width="440"><br>
      <sub><b>Downloads &amp; History</b> — Video/MP3 toggle, queue filters, and platform badges</sub>
    </td>
  </tr>
</table>

---

## Features

### Desktop Shell & Navigation
- **Pure-Rust Studio Obsidian UI:** Categorized Settings rail (**General**, **Filters & Privacy**, **Screen Time**, **Downloads**, **Memory & System**, **Accounts & Updates**) with instant cross-category search, responsive narrow-window collapse, real Segoe UI SemiBold + Consolas monospace typography, forced dark titlebar, dynamic bottom-bar tint matching the active page, single-instance window locking, and unified taskbar grouping across main & PiP windows.
- **Refined Bottom Dock (`44 px`):** Unified segmented platform switcher with live TikTok/Instagram indicator dots, inline search pill, vector Pin toggle, tabular speed/blocked/usage indicators, and live download count badges.
- **Split View (`Ctrl+Shift+V`):** Watch TikTok and Instagram side-by-side in one window.
- **Always on Top (`Ctrl+Shift+T`) & System Tray:** Pin the window above other apps or minimize cleanly to the Windows notification area.
- **Smart Address & Search Bar (`Ctrl+L`):** Paste any TikTok/Instagram link (including `vm.tiktok.com`, `vt.tiktok.com`, `instagr.am`), type `@username` to jump straight to a profile, or type any query to search the active site. Cross-platform links route automatically; external links open in your default browser; OAuth sign-in pop-ups (Google, Apple, Facebook, X) work seamlessly.

### Picture in Picture (`Ctrl+Shift+P`)
- **Full playback controls:** Play/pause, progress bar, seeking, 10 s forward/back skips, mute sync, and next/previous post on both TikTok and Instagram.
- **Decluttered floating action pill:** A compact `30 px`-tall translucent horizontal glass pill (**Like**, **Save**, **Download**, **Volume**) tucked neatly below the PiP titlebar — never overlapping center controls, the progress bar, or native buttons — tracking PiP moves and resizes smoothly via `SetWindowPos`.
- **Inline volume slider & mute:** Click the speaker icon to mute/unmute, hover it to expand an inline **0–100% horizontal volume slider** (click or drag), or scroll over the speaker/slider.
- **Effortless skipping:** Scroll the **mouse wheel** (down = next, up = previous) or press your mouse's **Forward / Back side buttons** anywhere over the PiP window.
- **Calm aspect-ratio transitions, persisted layout & Lock PiP Size:** Remembers your preferred PiP window size and corner across restarts (DPI- and multi-monitor-aware), ignores minor (<10%) aspect-ratio differences, clamps extreme ratios (`9:16`–`16:10`), settles smoothly to your pinned corner, and includes a **Lock PiP window size** toggle in Settings if you never want PiP to resize.
- **TikTok photo-post PiP & global hotkeys:** Supports TikTok photo slideshows in PiP, multi-locale Instagram Like/Save/Audio controls (18+ languages), plus optional system-wide hotkeys (`Ctrl+Alt+←/→/P/L`).

### Playback, Viewing & Capture
- **Speed control:** Cycle `1× / 1.5× / 2×` in the dock, or **hold `Space`** for instant `2×` speed.
- **Volume cap & memory:** Remembers volume per site and enforces a configurable maximum volume cap (`10%–100%`).
- **Clean View (`Ctrl+Shift+H`):** Hides on-video captions, sidebars, and UI overlays.
- **Full-Res Frame Grab (`Ctrl+Shift+S`):** Saves the current video frame at native resolution as a lossless PNG.
- **Clean Link Copy (`Ctrl+Shift+C`):** Copies the current post URL with tracking parameters stripped.
- **Auto-Advance & Auto-Unmute:** Optional auto-next when a video finishes, plus automatic unmuting on Instagram.

### Ad, Tracker & Feed Filtering
- **WebView2 network blocker:** Cancels Google/Meta/TikTok ad & analytics domains, numbered/regional TikTok telemetry servers (`mcs`/`mon`/`log`), and Instagram logging/beacon endpoints, with a live blocked counter in the dock.
- **Feed scrubbing & DOM filters:** Strips sponsored posts from TikTok JSON responses before they load and hides sponsored items in the DOM.
- **Muted Keywords & Hashtags:** Comma-separated words or hashtags to automatically hide or skip matching posts.
- **Instagram DMs-only mode:** Keeps `/direct/inbox/` (and login/2FA flows) accessible while blocking Home, Reels, and Explore feeds.
- **Distraction toggles:** Hide Sponsored posts, Suggested posts, TikTok Shop, Reels tab, Explore, LIVE, engagement counts, and Grayscale mode.

### Downloads & Watch History (`Ctrl+D`)
- **Quality presets, MP3 & Carousels:** In-page download buttons, `Ctrl+D`, one-click clipboard downloads (`Ctrl+Shift+D` or inline dock button when Clipboard Link Watcher is on), a unified paste-URL bar with **Best / 1080p / 720p / MP3** presets, and queue filter tabs (**All / Active / Done / Failed**). Videos and MP3s use [yt-dlp](https://github.com/yt-dlp/yt-dlp) (auto-downloaded and SHA-256 verified on first use) with automatic `ffmpeg` detection; photos & multi-image carousels download directly at full resolution via native WinHTTP.
- **Hardened cookie handoff:** Passes signed-in session cookies to `yt-dlp` in temporary `cookies-*.txt` files that are overwritten with zeroes before deletion and swept on startup and clean shutdown.
- **Parallel queue & Watch History:** Up to 2 concurrent downloads with progress, speed, ETA, cancel, retry, platform-tinted `TT`/`IG` badges, and **Show in folder**, plus a local **Recently Watched** list of your last 50 posts.

### Screen Time, Quiet Hours & Focus
- **Daily counter & 7-day stacked chart:** Live foreground timer in the dock (amber near limit, crimson when over) and a color-coded 7-day TikTok (cyan) / Instagram (rose) stacked breakdown with a dashed daily-limit threshold line (60-day local retention).
- **Combined & per-platform daily limits + Quiet Hours:** Set an overall daily limit and/or separate TikTok and Instagram daily budgets, plus scheduled Quiet Hours (`HH:MM`–`HH:MM`, supports midnight wraparound like `23:00`–`07:00`). Limits scope cleanly per platform so hitting one site's budget doesn't lock out the other or your Downloads/Settings.
- **Focus controls:** Configurable start platform & start feed (Home / Following), **Pause on tab switch**, **Pause on blur**, and **Mute on blur** (auto-unmutes on refocus).

### Memory, Power-User & Security
- **Memory & Battery Saver:** Lazy tab loading, 1.5 s hidden-tab suspension (0% CPU), dock-strip framebuffer shrinking while browsing, configurable idle unload (10 min default, 2 min on battery), optional `--enable-low-end-device-mode`, optional `--disable-gpu`, and one-click **Clear WebView2 Cache** (preserves sign-ins).
- **Strict TypeScript Site Scripts:** Injected TikTok and Instagram scripts live under `ui/src/` (`strict: true`, `noUncheckedIndexedAccess: true`), share a typed `SiteMsg` IPC contract matching `src/ipc.rs`, include unit-tested pure helpers (`ui/tests/helpers.test.mjs`), and compile via `esbuild` into standalone browser IIFEs (`ui/dist/`).
- **Profiles, customization & backups:** Built-in **Profile Switcher** in Settings → Accounts & Updates (plus `--profile=<name>` CLI flag), `%APPDATA%\RotMaxxing\custom.css`, resilient JSON Settings & Usage **Export / Import**, custom HTTP/SOCKS proxy, **Clipboard Link Watcher**, and per-site **Sign Out**.
- **Hardened host & fail-closed updater:** Typed, 16 MiB-capped IPC validator (`src/ipc.rs`), RFC 3986 `url` parsing, native WinHTTP client with HTTPS-only redirects (`src/http.rs`), and an auto-updater with rate-limit-free GitHub fallback, fail-closed SHA-256 MSI verification, and a PowerShell-free `--finish-update` helper.

---

## Install

| Option | File | Notes |
| --- | --- | --- |
| **Installer *(recommended)*** | [RotMaxxing-x64.msi](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi) | Per-user install (`%LOCALAPPDATA%\Programs\RotMaxxing`), no admin needed, Start menu & desktop shortcuts, in-app auto-updates |
| **Portable `.exe`** | [RotMaxxing.exe](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe) | Single ~1.9 MB standalone binary — run anywhere |
| **Portable `.zip`** | [RotMaxxing-windows-x64.zip](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip) | Compressed portable bundle (~960 KB) |

> **SmartScreen & Checksum:** Releases are currently unsigned, so Windows SmartScreen may prompt on first run (*More info → Run anyway*). You can verify the installer against the SHA-256 digest shown on the release page:
> ```powershell
> Get-FileHash .\RotMaxxing-x64.msi -Algorithm SHA256
> ```
> Windows 11 includes WebView2; Windows 10 users may need the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

---

## Keyboard Shortcuts

<details open>
<summary><b>In-App &amp; Global Hotkeys</b></summary>

| Keys | Action |
| --- | --- |
| `Ctrl+1` / `Ctrl+2` | Switch to TikTok / Instagram |
| `Ctrl+3` / `Ctrl+,` | Open Downloads & History / Settings |
| `Ctrl+L` | Focus & select-all address / search bar |
| `Ctrl+D` | Download current post |
| `Ctrl+Shift+D` | Download TikTok/Instagram link from clipboard |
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
| `Ctrl+Alt+→` / `←` | Global PiP Next / Previous post *(optional, enable in Settings)* |
| `Ctrl+Alt+P` / `L` | Global PiP Play/Pause / Like *(optional, enable in Settings)* |

</details>

<details>
<summary><b>CLI Flags &amp; Environment Variables</b></summary>

| Option | Description |
| --- | --- |
| `--start=<page>` | Launch directly into `tiktok`, `instagram`, `downloads`, or `settings` |
| `--profile=<name>` | Use an isolated WebView2 profile (`WebView2-<name>`) and separate instance lock |
| `ROTMAXXING_MULTI_INSTANCE=1` | Allow launching multiple windows on the same profile |
| `ROTMAXXING_EXTRA_ARGS="..."` | Append custom Chromium flags to WebView2 |

</details>

---

## Privacy & Storage

RotMaxxing has **zero analytics, telemetry, or third-party servers**. It connects only to **TikTok**, **Instagram** (plus OAuth sign-in providers), and **GitHub** (optional updates & `yt-dlp`).

- **Settings, screen time, watch history, download list, `custom.css`:** `%APPDATA%\RotMaxxing`
- **WebView2 profile, cookies, cached `yt-dlp.exe`, temp files:** `%LOCALAPPDATA%\RotMaxxing`
- **Downloads & frame grabs:** `%USERPROFILE%\Downloads\RotMaxxing` *(configurable in Settings)*

---

## Building from Source

Requires [Node.js](https://nodejs.org) (20+) and [Rust](https://rustup.rs) (MSVC toolchain) on Windows 10/11:

```powershell
# 1. Typecheck, test, and bundle the injected WebView2 TypeScript scripts (ui/src -> ui/dist)
Push-Location ui
npm ci
npm run typecheck
npm test
npm run build
Pop-Location

# 2. Build and test the native Rust app
cargo build --release
cargo test --release
```

To build the per-user `.msi` installer (requires [WiX 5](https://wixtoolset.org/) with `WixToolset.UI.wixext` and `WixToolset.Util.wixext`):

```powershell
.\installer\build.ps1
```

<details>
<summary><b>Project Architecture</b></summary>

| Path | Role |
| --- | --- |
| `src/main.rs` | Window, `egui` event loop, WebView2 views, split view, tab lifecycle, screen time & quiet hours |
| `src/ui/` | Modular native Rust `egui` UI (`dock.rs`, `downloads.rs`, `settings.rs`, `widgets.rs`, `mod.rs`) |
| `src/egui_gdi.rs` | Software GDI rasterizer (dock-strip fast path), Segoe UI SemiBold/Consolas font loader, Win32 input bridge |
| `src/ipc.rs` | Typed, size-bounded IPC message parser and validator for site scripts |
| `src/pip_overlay.rs` | Layered Win32 horizontal PiP pill (Like/Save/Download/Volume + inline slider + wheel/side-button skip) |
| `src/win.rs` | Win32 & WebView2 bindings (blocker, dark titlebar, tray, global hotkeys, DPI-aware PiP persistence) |
| `src/http.rs` | Native WinHTTP HTTPS client (RFC 3986 `url` parsing, HTTPS-only redirects) |
| `src/downloads.rs` | Download queue (`yt-dlp` quality presets & MP3, `ffmpeg` detection, WinHTTP photos, zero-wiped temp cookies) |
| `src/update.rs` | GitHub release check (API + web fallback), fail-closed SHA-256 MSI verification, `--finish-update` runner |
| `src/platforms.rs` | Site URLs, OAuth hosts, DMs-only path policy, post/media URL matchers, and ad/tracker blocklist |
| `src/store.rs` | Typed `serde` config & usage schemas with resilient per-field JSON merge and atomic persistence |
| `ui/src/types.ts` | Strict IPC (`SiteMsg`), filter, adapter, and WebView2/DOM global type contracts |
| `ui/src/helpers.ts` | Pure, unit-tested helpers (TikTok ad scrubbing, Instagram payload/aria matchers, PiP sizing, DMs-only path check) |
| `ui/src/common.ts` | Shared page-script runtime (filters, keywords, PiP controls, speed, volume, frame grab, clean view) |
| `ui/src/tiktok.ts` | TikTok adapter (JSON ad scrubbing, PiP mirror, photo PiP, Like/Save, skip) |
| `ui/src/instagram.ts` | Instagram adapter (DMs-only guard, feed filtering, Reels/carousel download, auto-unmute, multi-locale Like/Save) |
| `installer/` | WiX 5 `.msi` definition and build script |
| `packaging/` | Ready-to-submit Scoop and WinGet package manifests |

</details>

---

## Contributing

Bug reports and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup and checks.

---

## License

[MIT](LICENSE). Not affiliated with TikTok, ByteDance, Instagram, or Meta.
