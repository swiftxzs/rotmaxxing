# RotMaxxing — Design System (`DESIGN.md`)

## Visual Direction (Operate Mode)
**Obsidian Glass & Brand Cyan / Rose** — ultra-clean dark surfaces (`#0B0C10` → `#151821`) accented by restrained TikTok cyan (`#22D3EE`) for primary interactive state and Instagram rose (`#F43F5E`) strictly for platform attribution and charts.

## Palette & Contrast Floor
All text tokens meet or exceed **WCAG AA ≥ 4.5:1** contrast on their host surface.

| Token | Hex | Role |
| --- | --- | --- |
| `BG` / `RAIL` | `#0B0C10` / `#101218` | Canvas ground and 224 px settings rail |
| `PANEL` / `PANEL2` | `#151821` / `#1C202C` | Primary cards and secondary tracks |
| `INPUT_BG` | `#0E1016` | Search & numeric input fields |
| `LINE` / `LINE_STRONG` | `#232736` / `#363D52` | Hairline dividers and control borders |
| `TEXT` / `TEXT_SUB` / `MUTED` | `#F3F5F8` / `#B8BFCE` / `#949DB2` | Primary, secondary, and muted captions (≥ 6.2:1 on `PANEL`) |
| `ACCENT` / `ACCENT_BG` | `#22D3EE` / `#0E2933` | Active nav, toggles, primary actions |
| `TIKTOK` / `INSTAGRAM` | `#22D3EE` / `#F43F5E` | Platform badges and 7-day stacked usage bars |

## Typography
- **UI**: `Segoe UI` & `Segoe UI SemiBold` (`21` px page heading, `18` px rail title, `13` px controls, `11–12.5` px subtitles/badges).
- **Telemetry**: `Consolas` monospace strictly for versions, timers, shortcut hints, and queue stats.

## Signature Move
**44 px Native Rust Bottom Dock + 30 px Translucent PiP Control Pill** — zero-overhead software GDI chrome that dynamically tints to match active pages while suspending background tabs to 0% CPU.

## Craft Constraints
- Per-tab scroll isolation across all 6 Settings tabs; responsive collapse below `840 px`.
- Zero nested cards, zero telemetry, fail-closed SHA-256 verification for in-app MSI updates and `yt-dlp`.
