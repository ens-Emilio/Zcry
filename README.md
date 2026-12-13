<div align="center">

# ZeroFlow

**Circle anything on screen. Results are ready before you let go.**

Version `0.1.1`

</div>

[Circle to Search](https://search.google/ways-to-search/circle-to-search/) from Android, now on your Linux desktop.
Fork of [CircleFlow](https://github.com/keekyslusus/CircleFlow) (Windows/WPF, up to 0.5.6 feature parity) rebuilt for Linux with Tauri + Svelte.

Press a shortcut, circle or select any area, and search it with Google Lens, Yandex Images, Pinterest or trace.moe. Recognize music with Shazam, read QR codes, translate on-screen text or images, and query text selections directly.

## Status

Active Linux port (`v0.1.1`). See [docs/PLAN_CONVERSION.md](docs/PLAN_CONVERSION.md) for the conversion checklist (Phases 0-10), [PROGRESS.md](PROGRESS.md) for implementation milestones, and [docs/PRIVACY.md](docs/PRIVACY.md) for privacy and data handling.

[![Languages](https://img.shields.io/github/languages/top/ens-Emilio/ZeroFlow)](https://github.com/ens-Emilio/ZeroFlow)

## Features (including v0.1.1 / CircleFlow 0.5.4-0.5.6 parity)

- **Selection & Overlay**: Freehand lasso, overlay pen drawing, `Ctrl+A` quick selection, animated selection glow, canvas zoom camera, and system accent integration.
- **Hotkeys & Capture**: Global hotkey (`Ctrl+Alt+Z` default, `Print Screen` support, and pause/resume hotkeys) via `xdg-desktop-portal`.
- **Visual Search & OCR**: Google Lens (visual search and Lens OCR), Yandex Images, Pinterest, trace.moe, local Tesseract OCR (`leptess`) with selectable text overlay, and local QR scanning (`rxing`).
- **Translation & Text AI**: Persistent translation target language selector, Google in-situ image translation with image upscaling, LibreTranslate text translation, and text-only AI Mode.
- **Music Recognition**: Shazam audio fingerprinting over PipeWire system audio monitor (`parec` with native `pw-record` fallback) and local music history.
- **Reliability & Docs**: HTML fixture tests for Google image translation challenge parsing (`cargo test`), plus documented privacy guarantees in [docs/PRIVACY.md](docs/PRIVACY.md).

## Stack

- **Shell/core**: Rust (Tauri v2)
- **UI**: Svelte 5 (runes) + TypeScript, Canvas 2D overlay
- **Capture**: xdg-desktop-portal (ScreenCast) + PipeWire
- **Audio loopback**: PipeWire (`parec` / `pw-record` fallback, for Shazam)
- **OCR**: Tesseract (`leptess`)
- **QR**: `rxing`

## Privacy

ZeroFlow keeps screen captures in memory during active overlay sessions, runs Tesseract OCR and `rxing` QR scanning 100% offline, and sends data to cloud providers only when you explicitly invoke an online action. Settings live locally in `$XDG_CONFIG_HOME/zeroflow/settings.json`. Read the full breakdown in [docs/PRIVACY.md](docs/PRIVACY.md).

## Build

Requirements: Rust, Node 20+, Tauri v2 CLI, plus system deps (`libtesseract`, `libpipewire`, `gtk3`, `webkit2gtk-4.1`).

```sh
pnpm install
pnpm tauri dev
```

See [docs/PACKAGING.md](docs/PACKAGING.md) for AppImage and Debian bundle instructions.

## License

GPL-3.0-or-later (inherited from CircleFlow). See `LICENSE`, `THIRD_PARTY_NOTICES.txt`, `THIRD_PARTY_LICENSES`.
