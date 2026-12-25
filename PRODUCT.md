# RotMaxxing — Product Context

## Purpose
RotMaxxing is an ultra-light (~1.8 MB) pure-Rust Windows desktop shell for **TikTok** and **Instagram** built on `egui` + direct Win32 + the OS WebView2 runtime. No Electron, no bundled Chromium, and zero telemetry.

## Surface Mode
**Operate** — users open RotMaxxing to browse TikTok/Instagram cleanly (or lock Instagram to DMs-only), watch in upgraded Picture in Picture, download media with quality presets, enforce daily screen-time budgets & quiet hours, and keep idle CPU at 0%.

## Platform
`windows-native` (Rust `egui` software GDI renderer + Win32 native window + WebView2 child controllers + TypeScript injected site adapters).

## Users
1. **Focus-Conscious Social User** — uses Instagram DMs-only mode, muted keywords, ad/Shop/LIVE blockers, combined & per-platform daily screen-time limits, and Quiet Hours to stop doomscrolling.
2. **Multitasker & Media Collector** — uses upgraded floating PiP (Like/Save/Download/inline volume + scroll-skip), Split View (`Ctrl+Shift+V`), RAM Saver, and 1-click `yt-dlp` Best/1080p/720p/MP3 downloads.

## Primary Actions
- **Dock Bar**: Switch TikTok / Instagram / Split View, enter `@username` or paste links, check live ad-block count and screen-time timer, open Downloads or Settings.
- **Settings**: Search across 6 categorized tabs (`General`, `Filters & Privacy`, `Screen Time`, `Downloads`, `Memory & System`, `Accounts & Updates`).
- **Downloads & History**: Queue links with quality presets, filter active/done/failed items, open destination folder, and inspect watch history.
