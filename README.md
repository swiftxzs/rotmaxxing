<p align="center">
  <img src="assets/logo.png" alt="RotMaxxing logo" width="150">
</p>

<h1 align="center">RotMaxxing</h1>

<p align="center">
  A Windows app for TikTok and Instagram. It blocks ads and trackers, and adds downloads,<br>
  picture in picture and a screen-time counter.
</p>

<p align="center">
  <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi"><b>Download the installer (.msi)</b></a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe">portable .exe</a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip">.zip</a>
  · <a href="https://github.com/swiftxzs/rotmaxxing/releases">all releases</a><br>
  <sub>Windows 10 and 11, 64-bit. About 2 MB. No admin rights needed.</sub>
</p>

<p align="center">
  <img src="docs/settings.png" alt="RotMaxxing with its settings open" width="900">
</p>

## What it does

**Both sites in one window.** TikTok and Instagram are one click apart in a bar along the bottom.
The bar takes the colour of the site you're on. Each site keeps its own sign-in on your computer.

**Ads and tracking**
- Ad requests are cancelled before they load. On TikTok, ads are also removed from the feed data,
  so an ad video is never downloaded.
- Sponsored posts are hidden on Instagram and skipped on TikTok.
- TikTok's event logging and Instagram's logging are blocked, and so is Instagram passing your
  sign-in on to Facebook. Common ad networks (Google, Meta pixel, Criteo, Taboola, Amazon and
  others) are blocked too.
- Feeds, videos and the sites' security checks still load. A counter in the bottom bar shows how
  many requests were blocked.

**Optional filters** (in Settings): hide suggested posts, the Reels tab and Explore on Instagram;
hide LIVE and Shop on TikTok; hide like, view and follower counts; show everything in grayscale.

**Picture in picture.** The PiP button, or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd>, moves the
video into a small window that stays on top. Its next and previous buttons change the post. While it's
open, the app shows a label where the video was. On TikTok the window changes shape with each post
(portrait, square, landscape), keeps the size you set, and works with photo posts too.

**Auto next** (off by default). When a video ends, the next post starts, in the app or in picture
in picture.

**Instagram with sound.** Reels and videos start unmuted. If you mute one, it stays muted until
you restart the app.

**Downloads**
- A download button on each post: under Share in TikTok's feed, after Save in TikTok's full-screen
  viewer, and in the top-right corner of Instagram posts. <kbd>Ctrl</kbd>+<kbd>D</kbd> saves the
  post on screen, and the Downloads page takes pasted links.
- Videos come through [yt-dlp](https://github.com/yt-dlp/yt-dlp) in the best available quality, using
  your sign-in. The app downloads yt-dlp the first time you save a video, and keeps it only if its
  SHA-256 matches the published checksum.
- Photos are saved at full size, including Instagram carousels and TikTok photo posts.
- Files go to `Downloads\RotMaxxing` (you can change this) as `author - post id.ext`.

**Screen time.** Today's time on each site is shown in the bottom bar, with a 7-day chart in
Settings. You can set a daily limit; when you reach it, the app pauses and asks whether to stop or
give you five more minutes.

**Updates.** The app checks GitHub for a new release at start and every six hours. When there is
one, an Update button appears in the bottom bar. It asks first, then downloads the installer,
checks it against the checksum GitHub lists, installs it and reopens the app. You can turn the
check off in Settings. The portable exe opens the release page instead.

**Also:** a search box for searches, `@usernames` and links; a *For you / Following* switch;
back, forward, zoom and full screen. Links to other sites open in your normal browser.

## Memory

RotMaxxing uses Windows' built-in WebView2 engine instead of shipping a browser, so the exe is
about 1 MB and its own process about 4 MB. Most memory goes to the pages themselves:

| Setting | Effect |
| --- | --- |
| Sleep the app you're not looking at (on) | Suspends the hidden site so it uses no CPU |
| Close it after 10 minutes (on) | Frees 70–120 MB; the site reloads when you go back |
| Low memory mode (on) | Smaller browser caches, about 80 MB less on TikTok |

A site isn't loaded until you open it. Measured on Windows 11, with all processes counted:
about 345 MB with Instagram open, and 670–850 MB on TikTok's Explore page, depending on the videos.

## Your data

The app only talks to TikTok, Instagram and, for updates and yt-dlp, GitHub.

| What | Where |
| --- | --- |
| Settings, screen time, download history | `%APPDATA%\RotMaxxing` |
| Sign-ins and site data | `%LOCALAPPDATA%\RotMaxxing` |
| Downloads | `Downloads\RotMaxxing`, or the folder you choose |

Uninstalling keeps your sign-ins and settings. **Settings → Accounts** signs you out of either site.

## Install

1. Download [RotMaxxing-x64.msi](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-x64.msi) and open it.
2. Accept the MIT license and click *Install*. It installs for your user only, so there's no admin
   prompt. You get a Start menu entry and a desktop shortcut.
3. Later versions install over it, from the app's Update button or by running a newer .msi.
   Uninstall from **Settings → Apps → Installed apps**.

The [portable exe](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing.exe)
runs from any folder. Use the [.zip](https://github.com/swiftxzs/rotmaxxing/releases/latest/download/RotMaxxing-windows-x64.zip)
if your browser blocks .exe downloads.

The files aren't code-signed, so Windows may show *"Windows protected your PC"* the first time.
Click **More info → Run anyway**. To check a file, compare `Get-FileHash .\RotMaxxing-x64.msi`
with the SHA-256 shown on the release page.

Windows 11 includes WebView2. On Windows 10, install the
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

**Why does picture in picture show "tiktok.com" in the corner?**
WebView2 draws the site's address there, and apps can't change it.

**Is this against TikTok's or Instagram's rules?**
RotMaxxing shows their normal websites. It doesn't use private APIs, scrape accounts or automate
anything. Their terms of service still apply, so only download what you have the right to save.

**Mac or Linux?**
No. Ad blocking, sleeping hidden sites and picture in picture use Windows and WebView2 directly.

## Building

You need [Rust](https://rustup.rs) with the MSVC toolchain.

```powershell
cargo build --release
```

`target\release\rotmaxxing.exe --start=instagram` opens on Instagram regardless of Settings.

The installer needs [WiX](https://wixtoolset.org/) 5
(`dotnet tool install --global wix --version 5.0.2`, then
`wix extension add -g WixToolset.UI.wixext/5.0.2 WixToolset.Util.wixext/5.0.2`):

```powershell
.\installer\build.ps1
```

It writes `dist\RotMaxxing-<version>-x64.msi`.

### Layout

The window holds three WebView2 views on one browser engine: the app's own UI (bottom bar,
Settings, Downloads, served from inside the exe) and one view per site, created when you first open
it. Windowing comes from [tao](https://github.com/tauri-apps/tao) and
[wry](https://github.com/tauri-apps/wry); [webview2-com](https://github.com/wravery/webview2-rs)
covers request blocking and suspending hidden views.

| Path | Contents |
| --- | --- |
| `src/main.rs` | Window and views, switching and sleeping sites, UI messages, screen time |
| `src/win.rs` | Windows and WebView2 calls: request blocking, full screen, suspend, taskbar ID, picture-in-picture window size |
| `src/platforms.rs` | Site addresses, sign-in hosts and the blocklist (with tests) |
| `src/downloads.rs` | Download queue: yt-dlp for videos, curl for photos, yt-dlp setup |
| `src/update.rs` | Release check and installer download |
| `src/store.rs` | Settings, screen time and download history as JSON |
| `ui/` | The app's UI, and `site.js`, which runs inside both sites (filters, ad removal, auto next, picture in picture, download buttons, bar colour) |
| `assets/` | Logo and icon |
| `installer/` | The per-user .msi (WiX) |
| `electron/` | An early Electron prototype, kept for size comparison |

## Known limits

- Windows only.
- The sponsored and suggested filters match the sites' labels in English and several other
  languages. When TikTok or Instagram change their pages, `ui/site.js` may need updating. Please
  open an issue with a screenshot.

## Credits

The idea came from [Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop), a
desktop YouTube client. Video downloads use [yt-dlp](https://github.com/yt-dlp/yt-dlp).

## Disclaimer

RotMaxxing is not affiliated with TikTok, ByteDance, Instagram or Meta.

## License

[MIT](LICENSE)
