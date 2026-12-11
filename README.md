<p align="center">
  <img src="assets/logo.png" alt="RotMaxxing logo" width="150">
</p>

<h1 align="center">RotMaxxing</h1>

<p align="center">
  <b>TikTok and Instagram, without the junk.</b><br>
  A tiny Windows app that plays both feeds with no ads, no sponsored posts and no tracking,<br>
  and adds what the sites leave out: one-click downloads, picture in picture, auto next and screen time.
</p>

<p align="center">
  <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi"><img src="https://img.shields.io/badge/Download%20for%20Windows-Installer%20(.msi)-7c4dff?style=for-the-badge&logo=windows&logoColor=white" alt="Download RotMaxxing for Windows" height="44"></a>
  <br>
  <sub>Windows 10 / 11 · 64-bit · ~2 MB · no admin needed · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe">portable .exe</a> · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip">.zip</a> · <a href="https://github.com/swiftxzs/rotmaxxing/releases">all releases</a></sub>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/exe-~1%20MB-success" alt="exe size">
  <img src="https://img.shields.io/badge/written%20in-Rust-B7410E" alt="Rust">
  <img src="https://img.shields.io/badge/ads%20%26%20trackers-blocked-ff0050" alt="ads and trackers blocked">
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license">
</p>

<p align="center">
  <img src="docs/settings.png" alt="RotMaxxing with its settings open" width="900">
</p>

---

## At a glance

| | |
| --- | --- |
| 🧹 **Clean feeds** | Ads are removed before they load, sponsored posts are skipped or hidden, telemetry and trackers are blocked |
| ⬇️ **Save anything** | A download button on every post: videos, reels, photos, whole carousels and TikTok photo slideshows |
| 🖼️ **Picture in picture** | Any video, or a TikTok photo post, floats above your other windows with next/previous buttons |
| ⏭️ **Auto next** | Optional: when a video ends, the next post starts on its own |
| ⏳ **Screen time** | Daily totals per app, a 7-day chart and an optional daily limit |
| 🪶 **Tiny** | A ~1 MB exe on Windows' built-in browser engine; hidden apps sleep or close to give memory back |

## Watching

- **One window, two apps.** TikTok and Instagram sit one click apart in a slim bar along the
  bottom, so the feeds get almost the whole window. Each keeps its own sign-in on your computer.
- **Picture in picture.** Press the PiP button (or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd>) and
  the video keeps playing in a small floating window, and the app shows a label where the video
  was. Its next and previous buttons move to the next post without leaving it.
- **Smooth changes between posts.** On TikTok, every change of post in picture in picture is
  animated: the window reshapes to the next post (portrait, square, landscape) on a spring curve
  and the pictures cross-fade. The window keeps the size you gave it and stays in its corner.
  Photo posts work too: the window follows the slideshow.
- **Updates.** The app checks GitHub for new releases when it starts and every six hours. When
  one is out, an Update button appears in the bottom bar: it downloads the installer, checks it
  against GitHub's checksum, installs it and reopens the app. Turn it off or check by hand in Settings.
- **Instagram with sound.** Reels and videos start with sound on. Mute one yourself and the app
  leaves sound off until you restart it.
- **Auto next** (off until you turn it on in Settings). When a video or reel ends, the feed moves
  on to the next post, in the window or in picture in picture.
- **Search bar** for searches, `@usernames` or pasted links, plus a *For you / Following* switch to
  jump straight to the chronological feed.
- Back, forward, zoom and full screen; links to other sites open in your normal browser.
- One taskbar button for everything, picture in picture included.

## Clean feeds

**Ads**
- Ad requests are cancelled before they load.
- TikTok ads are taken out of the feed data itself, so an ad video is never downloaded or played.
- Sponsored posts on Instagram are hidden; anything TikTok marks as sponsored only on screen
  is skipped automatically.

**Tracking**
- TikTok's event logging (every view, scroll and tap) and its performance monitoring are blocked.
- Instagram's logging and metrics beacons are blocked, and so is Instagram passing your sign-in
  on to Facebook.
- Common ad and tracking networks are blocked everywhere: Google ads and analytics, the Meta
  pixel, Criteo, Taboola, Amazon ads and others.
- Only tracking is blocked: feeds, videos and the sites' security checks still load, so both
  sites work as usual. A shield in the bottom bar counts what was stopped.

**Less noise** (each one is a switch in Settings)
- Hide suggested posts, the Reels tab and Explore on Instagram
- Hide LIVE and Shop on TikTok
- Hide like, view and follower counts
- Grayscale, to make endless scrolling a little less gripping

## Saving posts

- A **download button on every post**: under Share in TikTok's feed, after Save in TikTok's
  full-screen viewer, and in the top-right corner of Instagram posts.
- **Videos and reels** in the best quality, through [yt-dlp](https://github.com/yt-dlp/yt-dlp), with
  your sign-in so private and login-only posts work.
- **Pictures** at full size: single photos, whole Instagram carousels and TikTok photo slideshows.
- <kbd>Ctrl</kbd>+<kbd>D</kbd> saves whatever is on screen, or paste a link on the Downloads page.
- Files land in `Downloads\RotMaxxing` (changeable) as `author - post id.ext`.
- yt-dlp is set up on your first video download and kept only if its SHA-256 matches the
  published checksum.

## Screen time

- Time spent today on each app, always visible in the bottom bar.
- A 7-day chart in Settings.
- An optional daily limit: when it's reached, RotMaxxing pauses and asks whether you're done or
  want five more minutes.

## Small and light

RotMaxxing uses the WebView2 engine that ships with Windows instead of bundling a browser, so
the whole app is a ~1 MB exe and its own process uses about 4 MB. The pages themselves use most
of the memory, and RotMaxxing keeps that down:

| Setting | What it does |
| --- | --- |
| Sleep the app you're not looking at | Pauses and suspends the hidden app, so it uses no CPU |
| Close the app you're not looking at after 10 min | Frees 70–120 MB; it reloads when you switch back |
| Low memory mode | Smaller browser caches, about 80 MB less on TikTok |
| Minimized | Runs in low-memory mode while audio keeps playing |

Instagram isn't loaded until you open it, and the other way round. Measured on Windows 11, all
processes together: Instagram open uses about 345 MB, and TikTok's Explore page 670–850 MB
(TikTok varies with the videos it serves).

## Your data

Nothing leaves your computer except the normal traffic to TikTok and Instagram.

| What | Where |
| --- | --- |
| Settings, screen time, download history | `%APPDATA%\RotMaxxing` |
| Sign-ins and site data | `%LOCALAPPDATA%\RotMaxxing` |
| Downloads | `Downloads\RotMaxxing`, or the folder you choose |

Uninstalling keeps your sign-ins and settings, so reinstalling picks up where you left off.
**Settings → Accounts** signs you out of either site.

## Install

**Installer (recommended)**

1. **[Download RotMaxxing-x64.msi](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi)** and open it.
2. Click *Next*, accept the MIT license and click *Install*. It installs just for you, so there's
   no admin prompt. Tick *Launch RotMaxxing* at the end.
3. You get a Start menu entry and a desktop shortcut. Newer versions install over the old one;
   uninstall any time from **Settings → Apps → Installed apps**.

**Portable:** [RotMaxxing.exe](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe)
runs from wherever you save it (or get the [.zip](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip)
if your browser blocks .exe files).

The files aren't code-signed yet, so Windows may say *"Windows protected your PC"* the first
time: click **More info → Run anyway**. Each [release](https://github.com/swiftxzs/rotmaxxing/releases)
lists the files' SHA-256, which you can compare with `Get-FileHash .\RotMaxxing.exe`.

WebView2 comes with Windows 11. On Windows 10, install the
[WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) if the app doesn't start.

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

## Questions

**Why does Task Manager show "Microsoft Edge WebView2" next to RotMaxxing?**
That's the browser engine RotMaxxing runs on. Newer Windows 11 versions list it as its own group;
Windows decides that, and the entries inside are labelled *WebView2: TikTok…* or *…RotMaxxing*.

**Why does picture in picture show "tiktok.com" in the corner?**
The browser engine draws the site's address there and doesn't let apps change it.

**Is this against TikTok's or Instagram's rules?**
RotMaxxing shows their real websites in a window. It doesn't use private APIs, scrape accounts or
automate anything; their terms of service still apply, and you should only download what you
have the right to save.

**Mac or Linux?**
Not yet. Ad blocking, sleeping hidden apps and picture in picture call Windows and WebView2
directly.

## Build it yourself

You need [Rust](https://rustup.rs) with the MSVC toolchain.

```powershell
cargo build --release
```

```powershell
.\target\release\rotmaxxing.exe
```

`rotmaxxing.exe --start=instagram` opens on Instagram instead of the start page set in Settings.

For the installer, add the [WiX Toolset](https://wixtoolset.org/) 5
(`dotnet tool install --global wix --version 5.0.2`, then
`wix extension add -g WixToolset.UI.wixext/5.0.2 WixToolset.Util.wixext/5.0.2`) and run:

```powershell
.\installer\build.ps1
```

It writes `dist\RotMaxxing-<version>-x64.msi`.

### How it's put together

One window holds three WebView2 views that share one browser engine: the app's own UI (bottom
bar, Settings and Downloads, served from inside the exe) and one view per site, created the
first time you open it. Windowing and views come from [tao](https://github.com/tauri-apps/tao)
and [wry](https://github.com/tauri-apps/wry); [webview2-com](https://github.com/wravery/webview2-rs)
covers what they don't, such as request blocking and suspending hidden views.

| Path | What's in it |
| --- | --- |
| `src/main.rs` | The window and views, switching and sleeping apps, messages from the UI, screen time |
| `src/win.rs` | Windows and WebView2 calls: request blocking, full screen, suspend/resume, the taskbar ID and picture-in-picture icon |
| `src/platforms.rs` | Site addresses, sign-in hosts and the ad, telemetry and tracker blocklist (with tests) |
| `src/downloads.rs` | The download queue: yt-dlp for videos, curl for pictures, and the checksum-checked yt-dlp setup |
| `src/store.rs` | Settings, screen time and download history as JSON |
| `ui/` | The app's UI, and `site.js`, which runs inside both sites: filters, feed ad removal, auto next, picture in picture, download buttons |
| `assets/` | The logo and the app icon |
| `installer/` | The per-user .msi (WiX): shortcuts, upgrades, uninstall |
| `electron/` | An early Electron prototype, kept for size comparison |

## Known limits

- Windows only, for now.
- The sponsored and suggested filters read the sites' labels in English and several other
  languages. When TikTok or Instagram change their pages, `ui/site.js` may need an update:
  please open an issue with a screenshot.

## Credits

The idea of a focused desktop app for a video site came from
[Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop), a YouTube client.
Downloads are powered by [yt-dlp](https://github.com/yt-dlp/yt-dlp).

## Disclaimer

RotMaxxing is not affiliated with, endorsed by or connected to TikTok, ByteDance, Instagram or
Meta. It displays their websites, and their terms of service apply.

## License

[MIT](LICENSE)
