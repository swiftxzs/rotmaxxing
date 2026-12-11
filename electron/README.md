> **This is the first version of RotMaxxing, built on Electron, kept for comparison.** The current app is the Rust + WebView2 version at the [root of this repo](../README.md), which is about 300 times smaller on disk and lighter on CPU.

# RotMaxxing

A desktop app for TikTok and Instagram, inspired by [Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop):
no browser tab, no sponsored posts, less noise, downloads built in.

## What it does

- **Both apps in one window**: TikTok and Instagram in a sidebar, each with its own sign-in kept on this computer
- **No ads**: ad, pixel and analytics requests are cancelled, and sponsored posts are hidden from the feed. The shield in the top bar counts what was blocked
- **Less noise** (Settings): hide suggested posts, the Reels tab, Explore, LIVE, Shop, and like, view and follower counts. Grayscale mode
- **Screen time**: time spent today per app in the status bar, a 7-day chart, and an optional daily limit that pauses the app
- **Downloads**: press Ctrl+D on any post or video, or paste a link. Uses yt-dlp with your signed-in session, so private and login-only posts work. yt-dlp can be fetched from inside the app (checked against its SHA-256)
- **Picture in picture** for any video, full screen, zoom, back/forward, and a search bar that takes searches, `@usernames` or links
- **For you / Following** switch: jump to the chronological Following feed
- Minimize to tray, remembers the window size, links to other sites open in your browser

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+1 / Ctrl+2 / Ctrl+3 | TikTok / Instagram / Downloads |
| Ctrl+, | Settings |
| Ctrl+L | Search or go to a link |
| Ctrl+D | Download the post on screen |
| Ctrl+Shift+P | Picture in picture |
| Alt+← / Alt+→ | Back / forward |
| Ctrl+R or F5 | Reload |
| Ctrl+= / Ctrl+- / Ctrl+0 | Zoom |
| F11 | Full screen |

## Run it

```powershell
npm install
```

```powershell
npm start
```

Build an installer and a portable .exe into `dist/`:

```powershell
npm run dist
```

## How it differs from Stream Tube

Stream Tube is a fully native client that talks to YouTube's internal API. TikTok and Instagram have
no comparable API that a client can use without being blocked (or getting the account flagged), so
RotMaxxing shows the real websites in an Electron shell and adds its features on top. Filters match
English labels ("Sponsored", "Suggested for you") plus a few common translations; if either site
changes its markup, the selectors in `src/preload-site.js` may need updating.

RotMaxxing is not affiliated with TikTok, ByteDance, Instagram or Meta.
