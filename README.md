<p align="center">
  <img src="assets/logo.png" width="112" height="112" alt="RotMaxxing — Native Windows desktop app for TikTok and Instagram" />
</p>

<h1 align="center">RotMaxxing — Lightweight Windows App for TikTok &amp; Instagram</h1>

<p align="center">
  <strong>TikTok and Instagram in one ultra-light pure-Rust Windows desktop app (~1.8 MB).</strong><br/>
  Upgraded Picture in Picture, WebView2 ad &amp; feed scrubbing, RAM Saver mode, quality-preset downloads, Instagram DMs-only focus, and per-platform screen-time limits.
</p>

<p align="center">
  <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/swiftxzs/rotmaxxing?color=007d8c" /></a>
  <a href="https://github.com/swiftxzs/rotmaxxing/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/swiftxzs/rotmaxxing/total?color=0f766e" /></a>
  <a href="https://github.com/swiftxzs/rotmaxxing/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/swiftxzs/rotmaxxing/actions/workflows/ci.yml/badge.svg" /></a>
  <a href="#get-started"><img alt="Windows x64" src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-1674ca" /></a>
  <a href="#architecture"><img alt="Rust + TypeScript" src="https://img.shields.io/badge/Rust-egui%20%2B%20TS-087e82" /></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-365469" /></a>
</p>

<p align="center">
  <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest"><strong>Download for Windows</strong></a> &nbsp;·&nbsp;
  <a href="#what-you-can-do">Features</a> &nbsp;·&nbsp;
  <a href="#showcase">Showcase</a> &nbsp;·&nbsp;
  <a href="#get-started">Get started</a> &nbsp;·&nbsp;
  <a href="#keyboard-shortcuts">Shortcuts</a> &nbsp;·&nbsp;
  <a href="#architecture">Architecture</a> &nbsp;·&nbsp;
  <a href="#documentation">Docs</a>
</p>

<p align="center">
  <img src="docs/images/rotmaxxing-demo.gif" alt="Live animated walkthrough of RotMaxxing — General, Filters & Privacy, Screen Time 7-day breakdown, Downloads, Memory & System, and Accounts & Updates" />
</p>

**RotMaxxing** is an open-source, native Windows shell for **TikTok** and **Instagram** built in **Rust (`egui` + direct Win32 + `webview2-com`)** with strict **TypeScript** site scripts running inside the OS-provided WebView2 runtime. No Electron, no bundled Chromium, and no extra UI WebView — just a ~1.8 MB native binary with zero telemetry.

> [!TIP]
> **SmartScreen &amp; verification:** Releases are currently unsigned, so Windows SmartScreen may prompt on first run (*More info → Run anyway*). Every release publishes `SHA256SUMS.txt` and in-app updates verify the installer's SHA-256 checksum fail-closed.

## What you can do

### Feature overview

| Area | Key Capabilities | Highlights |
| --- | --- | --- |
| **Desktop Shell &amp; Split View** | Pure-Rust Studio Obsidian `44 px` dock with dynamic page-tint matching, categorized Settings with instant search, **Split View** (`Ctrl+Shift+V`), **Always on Top** (`Ctrl+Shift+T`), minimize to tray, smart `@username`/link search bar (`Ctrl+L`), and built-in **Profile Switcher** for isolated accounts. | `~1.8 MB exe` · `Split View` · `Profiles` |
| **Upgraded Picture in Picture** | Compact `30 px` translucent glass pill (**Like · Save · Download · Volume** + inline 0–100% slider), scroll-wheel &amp; mouse side-button post skipping, persisted PiP size &amp; corner (DPI &amp; multi-monitor aware), calm aspect-ratio transitions, **Lock PiP Size**, TikTok photo-slideshow PiP, multi-locale Instagram controls (18+ languages), and optional global hotkeys. | `Glass pill` · `Photo PiP` · `18+ locales` |
| **Ad, Tracker &amp; Focus Filters** | WebView2 network blocker (ad networks, Meta/TikTok pixels, regional telemetry), TikTok JSON feed ad scrubbing, custom **Muted Keywords &amp; Hashtags**, **Instagram DMs-only mode** (blocks Home/Reels/Explore while keeping `/direct/inbox/` &amp; login), plus toggles for Shop, LIVE, Suggested, Reels, Explore, counts, and Grayscale. | `DMs-only IG` · `JSON scrub` · `Muted words` |
| **Downloads &amp; Capture** | In-page buttons, `Ctrl+D`, one-click clipboard downloads (`Ctrl+Shift+D` or dock watcher button), **Best / 1080p / 720p / MP3** presets via SHA-256 verified `yt-dlp` with automatic `ffmpeg` detection, full-res WinHTTP carousel downloads, zero-wiped temp cookie files, lossless PNG frame grab (`Ctrl+Shift+S`), and clean link copy (`Ctrl+Shift+C`). | `Best/1080p/720p/MP3` · `Ctrl+Shift+D` |
| **Screen Time &amp; Quiet Hours** | Live dock timer, 7-day stacked TikTok/Instagram breakdown chart (60-day retention), **combined + per-platform daily limits** with independent snoozes, **Quiet Hours** (`HH:MM`–`HH:MM` with midnight wrap), plus pause/mute on tab switch or window blur. | `Per-site limits` · `Quiet Hours` · `7-day chart` |
| **Zero-CPU Memory &amp; Privacy** | Lazy tab loading, 1.5 s background-tab suspension (**0% CPU**), **WebView2 RAM Saver mode** (blocks web fonts, beacons &amp; off-screen video preloads; caps JS heap at 256 MB &amp; renderer count to 1 with automatic `ProcessFailed` crash recovery), dock-strip framebuffer shrinking, auto-unload after 10 min (2 min on battery), custom CSS, and resilient JSON Export &amp; Import. | `RAM Saver` · `0% CPU idle` · `Backups` |

### Why people use RotMaxxing

- **Faster and lighter than browser tabs or Electron:** Uses the Windows system WebView2 runtime only for active site tabs, draws all chrome natively in Rust + GDI (~0.5 MB framebuffer), and suspends inactive tabs to `0% CPU` after 1.5 seconds.
- **Built for daily focus, not endless doomscrolling:** Lock Instagram to DMs-only, enforce separate daily budgets for TikTok and Instagram, hide engagement counts or Shop/LIVE clutter, and let Quiet Hours pause feeds automatically at night.
- **PiP that actually feels native:** Scroll or click mouse side buttons anywhere on the PiP window to skip videos, adjust volume inline without leaving PiP, and keep your exact PiP corner and size across restarts.
- **Zero telemetry &amp; hardened updates:** Connects only to TikTok, Instagram (plus OAuth sign-in providers), and GitHub (optional updates &amp; `yt-dlp`). Uses typed 16 MiB-capped IPC, RFC 3986 URL validation, HTTPS-only WinHTTP redirects, and fail-closed SHA-256 MSI verification.

## Showcase

![RotMaxxing Settings](docs/settings.png)

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screentime.png" alt="Screen Time 7-day stacked chart and daily limits" width="440"><br>
      <sub><b>Screen Time</b> — 7-day TikTok &amp; Instagram breakdown with daily limit thresholds</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/downloads.png" alt="Downloads queue with filter tabs and history" width="440"><br>
      <sub><b>Downloads &amp; History</b> — Quality presets, queue filters, and platform badges</sub>
    </td>
  </tr>
</table>

## Get started

### 1. Install on Windows

| Option | Download | Notes |
| --- | --- | --- |
| **Installer *(recommended)*** | [RotMaxxing-x64.msi](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi) | Per-user install (`%LOCALAPPDATA%\Programs\RotMaxxing`), no admin needed, shortcuts &amp; in-app auto-updates |
| **Portable `.exe`** | [RotMaxxing.exe](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe) | Single ~1.8 MB standalone executable — run anywhere |
| **Portable `.zip`** | [RotMaxxing-windows-x64.zip](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip) | Compressed portable bundle (~950 KB) |

Windows 11 includes WebView2; Windows 10 users may need the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Verify checksums against `SHA256SUMS.txt`:

```powershell
Get-FileHash .\RotMaxxing-x64.msi -Algorithm SHA256
```

### 2. Build from source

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

To build the per-user `.msi` installer (requires WiX 5 with `WixToolset.UI.wixext` and `WixToolset.Util.wixext`):

```powershell
.\installer\build.ps1
```

## Keyboard shortcuts

<details open>
<summary><strong>In-app &amp; global hotkeys</strong></summary>

| Keys | Action |
| --- | --- |
| `Ctrl+1` / `Ctrl+2` | Switch to TikTok / Instagram |
| `Ctrl+3` / `Ctrl+,` | Open Downloads &amp; History / Settings |
| `Ctrl+L` | Focus &amp; select-all address / search bar |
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
<summary><strong>CLI flags, environment variables &amp; local storage</strong></summary>

| Option | Description |
| --- | --- |
| `--start=<page>` | Launch directly into `tiktok`, `instagram`, `downloads`, or `settings` |
| `--profile=<name>` | Use an isolated WebView2 profile (`WebView2-<name>`) and separate instance lock |
| `ROTMAXXING_MULTI_INSTANCE=1` | Allow launching multiple windows on the same profile |
| `ROTMAXXING_EXTRA_ARGS="..."` | Append custom Chromium flags to WebView2 |

**Local storage paths:**
- **Settings, screen time, watch history, downloads list, `custom.css`:** `%APPDATA%\RotMaxxing`
- **WebView2 profile, cookies, cached `yt-dlp.exe`, temp files:** `%LOCALAPPDATA%\RotMaxxing`
- **Downloads &amp; frame grabs:** `%USERPROFILE%\Downloads\RotMaxxing` *(configurable in Settings)*

</details>

## Architecture

<details>
<summary><strong>Source layout &amp; module responsibilities</strong></summary>

| Path | Role |
| --- | --- |
| `src/main.rs` | App state, event loop, split view, tab lifecycle, screen time, quiet hours, and crash recovery |
| `src/native_window.rs` | Direct Win32 main window, DPI scaling, borderless fullscreen, cursor, and re-entrancy-safe message loop |
| `src/webview.rs` | Direct `webview2-com` shared environment, child controllers, IPC origin filtering, accelerators, and cookies |
| `src/ui/` | Modular native Rust `egui` UI (`dock.rs`, `downloads.rs`, `settings.rs`, `widgets.rs`, `mod.rs`) |
| `src/egui_gdi.rs` | Software GDI rasterizer (dock-strip fast path), Segoe UI SemiBold/Consolas font loader, Win32 input bridge |
| `src/ipc.rs` | Typed, size-bounded IPC message parser and validator for site scripts |
| `src/pip_overlay.rs` | Layered Win32 horizontal PiP pill (Like/Save/Download/Volume + inline slider + wheel/side-button skip) |
| `src/win.rs` | Win32 &amp; WebView2 bindings (blocker, dark titlebar, tray, global hotkeys, DPI-aware PiP persistence) |
| `src/http.rs` | Native WinHTTP HTTPS client (RFC 3986 `url` parsing, HTTPS-only redirects) |
| `src/downloads.rs` | Download queue (`yt-dlp` quality presets &amp; MP3, `ffmpeg` detection, WinHTTP photos, zero-wiped temp cookies) |
| `src/update.rs` | GitHub release check (API + web fallback), fail-closed SHA-256 MSI verification, `--finish-update` runner |
| `src/platforms.rs` | Site URLs, OAuth hosts, DMs-only path policy, post/media URL matchers, and ad/tracker blocklist |
| `src/store.rs` | Typed `serde` config &amp; usage schemas with resilient per-field JSON merge and atomic persistence |
| `ui/src/types.ts` | Strict IPC (`SiteMsg`), filter, adapter, and WebView2/DOM global type contracts |
| `ui/src/helpers.ts` | Pure, unit-tested helpers (TikTok ad scrubbing, Instagram payload/aria matchers, PiP sizing, DMs-only path check) |
| `ui/src/common.ts` | Shared page-script runtime (filters, keywords, PiP controls, speed, volume, frame grab, clean view) |
| `ui/src/tiktok.ts` | TikTok adapter (JSON ad scrubbing, PiP mirror, photo PiP, Like/Save, skip) |
| `ui/src/instagram.ts` | Instagram adapter (DMs-only guard, feed filtering, Reels/carousel download, auto-unmute, multi-locale Like/Save) |
| `installer/` | WiX 5 `.msi` definition and build script |
| `packaging/` | Ready-to-submit Scoop and WinGet package manifests |

</details>

## Documentation

| I want to… | Open |
| --- | --- |
| Download the latest `.msi`, `.exe`, or `.zip` | [GitHub Releases](https://github.com/swiftxzs/rotmaxxing/releases/latest) |
| Read the product brief &amp; design system tokens | [PRODUCT.md](PRODUCT.md) · [DESIGN.md](DESIGN.md) |
| Inspect Scoop &amp; WinGet package manifests | [`packaging/scoop`](packaging/scoop/rotmaxxing.json) · [`packaging/winget`](packaging/winget/swiftxzs.RotMaxxing.yaml) |
| Report a bug or contribute | [Issues](https://github.com/swiftxzs/rotmaxxing/issues/new/choose) · [CONTRIBUTING.md](CONTRIBUTING.md) |
| View CI builds &amp; release workflows | [GitHub Actions](https://github.com/swiftxzs/rotmaxxing/actions) |

## License and credits

[MIT](LICENSE). Unofficial community project — not affiliated with TikTok, ByteDance, Instagram, or Meta.
