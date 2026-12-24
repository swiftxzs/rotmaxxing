# Contributing to RotMaxxing

Bug reports, fixes and documentation improvements are welcome.

## Reporting a problem

[Open an issue](../../issues/new/choose). Include the app version, Windows version and affected site. Remove cookies and account details from anything you attach.

## Setting up

You need Windows 10 or 11, [Node.js](https://nodejs.org) (20+), and [Rust](https://rustup.rs) with the MSVC toolchain.

```powershell
Push-Location ui
npm ci
npm run typecheck
npm test
npm run build
Pop-Location

cargo build --release
cargo test --release
```

## Sending a change

1. Fork the repository and create a branch from `main`.
2. Keep each pull request to one change. For anything large, open an issue first.
3. Run the commands above. GitHub Actions also checks every pull request.
4. Describe what you changed and how you tested it.

## Project notes

- Site changes usually belong in `ui/src/tiktok.ts` or `ui/src/instagram.ts`. Shared page runtime lives in `ui/src/common.ts`, pure unit-tested helpers live in `ui/src/helpers.ts` (`ui/tests/helpers.test.mjs`), and IPC/DOM contracts live in `ui/src/types.ts` (bundled into `ui/dist/` via `npm run build`).
- Test site changes on the live site. TikTok and Instagram change their pages often.
- The [README](README.md#building-from-source) lists what each source file does.
