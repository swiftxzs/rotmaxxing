<p align="center">
  <img src="assets/logo.png" alt="RotMaxxing logo" width="160">
</p>

<h1 align="center">RotMaxxing</h1>

<p align="center">
  TikTok and Instagram in one light desktop window for Windows.<br>
  No ads, no tracking, no sponsored posts. Auto next, downloads and screen time limits built in.<br>
  One ~1 MB exe, written in Rust on Windows' built-in WebView2.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6" alt="Windows">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20WebView2-B7410E" alt="Rust and WebView2">
  <img src="https://img.shields.io/badge/exe-~1%20MB-success" alt="exe size">
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license">
</p>

<p align="center">
  <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi"><img src="https://img.shields.io/badge/Download%20for%20Windows-Installer%20(.msi)-7c4dff?style=for-the-badge&logo=windows&logoColor=white" alt="Download RotMaxxing for Windows" height="44"></a>
  <br>
  <sub>Windows 10 / 11 · 64-bit · ~2 MB · no admin needed · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe">portable .exe</a> · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip">.zip</a> · <a href="https://github.com/swiftxzs/rotmaxxing/releases">all releases</a></sub>
</p>

<p align="center">
  <img src="docs/settings.png" alt="RotMaxxing settings" width="900">
</p>

## Why

I wanted TikTok and Instagram on my desktop without keeping browser tabs open,
without ads, sponsored posts or tracking, and without a 300 MB Electron app sitting in memory.
RotMaxxing shows the real websites, so sign-in and everything else works as
usual, and adds what the sites don't have on top.

Inspired by [Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop),
which does the same for YouTube.

## Features

**Auto next**
- When a video or reel ends, the next post starts on its own, in the feed or in picture
  in picture. Off by default; turn it on in **Settings → General → Auto next**

**No ads, no tracking**
- Ad, pixel and analytics requests are cancelled before they load
- The sites' own telemetry is blocked too: TikTok's event logging (every view, scroll and tap)
  and performance monitoring, Instagram's logging and metrics beacons, and Instagram passing
  your sign-in on to Facebook
- Common third-party ad and tracking networks (Google ads and analytics, Meta pixel, Criteo,
  Taboola, Amazon ads and others) are blocked everywhere
- Only tracking is blocked: the feeds, videos and the sites' security checks still load, so
  both sites work as usual
- Sponsored posts are hidden from both feeds. TikTok ads are taken out of the feed before
  they load, so they never play
- A shield in the bottom bar counts what was blocked

**Less noise** (each one can be turned on or off)
- Hide suggested posts, the Reels tab and Explore on Instagram
- Hide LIVE and Shop on TikTok
- Hide like, view and follower counts
- Grayscale mode, to make endless scrolling a little less gripping
- A *For you / Following* switch to jump straight to the chronological feed

**Screen time**
- Time spent today on each app in the bottom bar, and a 7-day chart
- An optional daily limit that pauses the app when you reach it

**Downloads**
- A **download button on every post and video**: under Share in TikTok's feed, after Save
  in TikTok's full-screen viewer, and on the top-right of the picture or video on
  Instagram. One click saves it.
- **Videos** in the best quality, through [yt-dlp](https://github.com/yt-dlp/yt-dlp)
  with your signed-in session, so private and login-only posts work
- **Pictures** at full size: Instagram photos and whole carousels, TikTok photo posts
- Or press <kbd>Ctrl</kbd>+<kbd>D</kbd> on whatever is on screen, or paste a link
- Saved to `Downloads\RotMaxxing` (changeable in Settings) as
  `author - post id.ext`
- yt-dlp is set up automatically on your first video download; it's kept only
  if its SHA-256 matches the published checksum

**Everything else**
- Both apps one click apart in a slim bottom bar, so the sites get almost the whole window,
  each with its own sign-in kept on your computer
- Picture in picture for any video, with next and previous buttons to skip to another post
  without leaving it. Works on TikTok photo posts too: the floating window shows the photo
  the slideshow is on. It carries the RotMaxxing icon and shares the app's taskbar button
- Full screen, zoom, back and forward
- A search bar that takes searches, `@usernames` or links
- Links to other websites open in your normal browser

## Light on memory and CPU

The pages themselves (TikTok's video feed above all) use most of the memory
in any app; RotMaxxing's own process uses about 4 MB. What it does about the rest:

- **One browser engine for everything.** The app's UI and both sites share a
  single WebView2 environment, and nothing is bundled.
- **Lazy loading.** Instagram isn't loaded until you open it (and the reverse).
- **Low memory mode** (on by default). Runs WebView2 in Chromium's
  low-end-device mode: smaller caches and GPU budgets. About 80 MB less on TikTok.
- **Close the hidden app after 10 minutes** (adjustable). Its whole process
  goes away and it reloads when you switch back. Saves 70–120 MB.
- **Sleep the hidden app.** Pauses its videos and suspends it, so it uses no
  CPU in the background.
- **Minimized = low memory**, while audio keeps playing.
- **Cheap filters.** The sponsored-post filter only reads content added since
  its last pass; ad blocking only inspects requests that match the blocklist.
- **Ads never load.** TikTok ads are taken out of the feed data, so no ad video
  is ever downloaded or played.

Measured on Windows 11 (private memory of all processes, CPU used over 15 s):

| | First build | Now |
| --- | --- | --- |
| Instagram open | 371–417 MB, 6.2 s CPU | 345 MB, 1.5–2.8 s CPU |
| TikTok Explore open | 700–780 MB, 8.6 s CPU | 674–851 MB*, 3.7–6.3 s CPU |
| Both open, hidden one closed | — | 70–120 MB less than keeping it |
| Size on disk | — | ~1 MB exe including its icon (the Electron version's runtime is 326 MB) |

\* TikTok varies by about ±100 MB between runs depending on which videos it serves.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| <kbd>Ctrl</kbd>+<kbd>1</kbd> / <kbd>2</kbd> / <kbd>3</kbd> | TikTok / Instagram / Downloads |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Settings |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | Search or go to a link |
| <kbd>Ctrl</kbd>+<kbd>D</kbd> | Download the post on screen |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | Picture in picture |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>→</kbd> | Back / forward |
| <kbd>Ctrl</kbd>+<kbd>R</kbd> or <kbd>F5</kbd> | Reload |
| <kbd>Ctrl</kbd>+<kbd>=</kbd> / <kbd>-</kbd> / <kbd>0</kbd> | Zoom |
| <kbd>F11</kbd> | Full screen |

## Download

**Installer (recommended)**

1. **[Download RotMaxxing-x64.msi](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi)** and open it.
2. Click through the setup: *Next* → accept the MIT license → *Install*. It installs just for
   you, so there's no admin prompt. Tick *Launch RotMaxxing* at the end to open it.
3. You get a Start menu entry and a desktop shortcut. Uninstall any time from
   **Settings → Apps → Installed apps**. Installing a newer version replaces the old one.

**Portable**: [RotMaxxing.exe](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe) runs from wherever you save it, no setup at all
(or the [.zip](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip) if your browser blocks .exe files).

Either way, Windows may show *"Windows protected your PC"* the first time because the files
aren't code-signed. Click **More info** → **Run anyway**. Uninstalling keeps your sign-ins and
settings, so reinstalling picks up where you left off.

Needs WebView2, which comes with Windows 11. On Windows 10, install the
[WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) first if it doesn't start.

Want to check the file? Each [release](https://github.com/swiftxzs/rotmaxxing/releases)
lists its SHA-256; compare it with `Get-FileHash .\RotMaxxing.exe` in PowerShell.
Or build it yourself from source below.

## Build and run

Needs [Rust](https://rustup.rs) with the MSVC toolchain. WebView2 comes with
Windows 11 (on Windows 10, install the
[WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)).

```powershell
cargo build --release
```

```powershell
.\target\release\rotmaxxing.exe
```

`rotmaxxing.exe --start=instagram` opens on Instagram instead of the start page
set in Settings.

To build the installer too, install the [WiX Toolset](https://wixtoolset.org/) 5
(`dotnet tool install --global wix --version 5.0.2`, then
`wix extension add -g WixToolset.UI.wixext/5.0.2 WixToolset.Util.wixext/5.0.2`) and run:

```powershell
.\installer\build.ps1
```

It writes `dist\RotMaxxing-<version>-x64.msi`.

## How it works

RotMaxxing is one window with three WebView2 views: the app's own UI (bottom
bar, settings and downloads pages, served from inside the exe) and one view
per site, created the first time you open it. It uses
[wry](https://github.com/tauri-apps/wry) and [tao](https://github.com/tauri-apps/tao)
(the window and webview libraries behind Tauri) directly, plus
[webview2-com](https://github.com/wravery/webview2-rs) for the WebView2 features
wry doesn't expose: request blocking, suspending hidden views, and full-screen video.

| Path | What it does |
| --- | --- |
| `src/main.rs` | Window, views, page switching, sleep/close of hidden apps, messages from the UI, screen time |
| `src/win.rs` | WebView2 and Windows calls: request blocking, full screen, suspend/resume, the picture-in-picture icon, dialogs |
| `src/downloads.rs` | Download queue: videos through yt-dlp (with cookies for signed-in downloads), pictures with curl, fetching yt-dlp with checksum check |
| `src/platforms.rs` | Site URLs, sign-in hosts, and the ad, telemetry and tracker blocklist (with tests) |
| `src/store.rs` | Settings, screen time and download history as JSON |
| `ui/` | The app's UI, and `site.js`, injected into both sites: filters, removing ads from TikTok's feed, auto next, picture-in-picture skip buttons, download buttons |
| `assets/` | The logo, and the app icon built from it |
| `installer/` | The .msi installer (WiX): per-user install, shortcuts, upgrades, uninstall |
| `electron/` | The first version, built on Electron, kept for comparison |

Your data stays on your computer: settings, screen time and download history in
`%APPDATA%\RotMaxxing`, sign-ins and site data in `%LOCALAPPDATA%\RotMaxxing`.

## Known limits

- Windows only: the ad blocking and sleep features call WebView2 directly.
- In Task Manager, newer versions of Windows 11 list the browser engine as its own
  **Microsoft Edge WebView2** group next to RotMaxxing instead of inside it. Windows decides
  this grouping and WebView2 has no setting for it; the entries inside are labelled
  *WebView2: TikTok…* or *…RotMaxxing*. Avoiding it would mean bundling a 150+ MB private copy
  of the engine, which would lose Windows' automatic security updates for it.
- Picture in picture shows the site's address (*tiktok.com*, *instagram.com*) in its corner;
  the browser engine draws it and it can't be changed.
- The sponsored and suggested filters match English labels plus a few common
  translations. If TikTok or Instagram change their pages, the selectors in
  `ui/site.js` may need updating.

## Disclaimer

RotMaxxing is not affiliated with, endorsed by or connected to TikTok, ByteDance,
Instagram or Meta. It displays their websites; their terms of service apply.
Download only content you have the right to save.

## License

[MIT](LICENSE)
