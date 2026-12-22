# Contributing to RotMaxxing

Bug reports, fixes and documentation improvements are welcome.

## Reporting a problem

[Open an issue](../../issues/new/choose). Include the app version, Windows version and affected site. Remove cookies and account details from anything you attach.

## Setting up

You need Windows 10 or 11 and [Rust](https://rustup.rs) with the MSVC toolchain.

```powershell
cargo build --release
cargo test --release
```

## Sending a change

1. Fork the repository and create a branch from `main`.
2. Keep each pull request to one change. For anything large, open an issue first.
3. Run the commands above. GitHub Actions also checks every pull request.
4. Describe what you changed and how you tested it.

## Project notes

- Site changes usually belong in `ui/tiktok.js` or `ui/instagram.js`. Shared page code lives in `ui/common.js`.
- Test site changes on the live site. TikTok and Instagram change their pages often.
- The [README](README.md#building-from-source) lists what each source file does.
