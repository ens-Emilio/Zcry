<div align="center">

# Zcry

**Zcry — Circle, capture, and search anything on your Linux screen**

Version `0.1.1`

</div>

[Circle to Search](https://search.google/ways-to-search/circle-to-search/) from Android, now on your Linux desktop.
Fork of [CircleFlow](https://github.com/keekyslusus/CircleFlow) (Windows/WPF, up to 0.5.6 feature parity) rebuilt for Linux with Tauri + Svelte.

Press a shortcut, circle or select any area, and search it with Google Lens, Yandex Images, Pinterest or trace.moe. Recognize music with Shazam, read QR codes, translate on-screen text or images, and query text selections directly.

## Status

Active Linux release (`v0.1.1`). See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for system design, [docs/PACKAGING.md](docs/PACKAGING.md) for builds, and [docs/PRIVACY.md](docs/PRIVACY.md) for privacy and data handling.

[![Languages](https://img.shields.io/github/languages/top/ens-Emilio/ZeroFlow)](https://github.com/ens-Emilio/ZeroFlow)

## Features (v0.1.1)

- **Selection & Overlay**: Freehand lasso, overlay pen drawing (`Ctrl+drag` / `Ctrl+Z`), `Ctrl+A` whole-screen selection, animated selection glow, canvas zoom camera, and system accent integration.
- **Hotkeys & Capture**: Global hotkey (`Ctrl+Alt+Z` default, `Print Screen` support, and pause/resume hotkeys) via `xdg-desktop-portal`.
- **Visual Search & OCR**: Google Lens (visual search and opt-in Lens OCR), Yandex Images, Pinterest, trace.moe, local Tesseract OCR (`leptess`) with selectable text overlay, and local QR scanning (`rxing`).
- **Translation & Text AI**: Persistent translation target language selector, Google in-situ image translation with image upscaling, LibreTranslate text translation, and text-only AI Mode.
- **Music Recognition**: Shazam audio fingerprinting over PipeWire system audio monitor (`parec` with native `pw-record` fallback) and local music history.
- **Privacy First**: Offline local OCR/QR and opt-in cloud actions documented in [docs/PRIVACY.md](docs/PRIVACY.md).

## Stack

- **Shell/core**: Rust (Tauri v2)
- **UI**: Svelte 5 (runes) + TypeScript, Canvas 2D overlay
- **Capture**: xdg-desktop-portal (ScreenCast) + PipeWire
- **Audio loopback**: PipeWire (`parec` / `pw-record` fallback, for Shazam)
- **OCR**: Tesseract (`leptess`)
- **QR**: `rxing`

## Privacy

Zcry keeps screen captures in memory during active overlay sessions, runs Tesseract OCR and `rxing` QR scanning 100% offline, and sends data to cloud providers only when you explicitly invoke an online action. Settings live locally in `$XDG_CONFIG_HOME/zeroflow/settings.json`. Read the full breakdown in [docs/PRIVACY.md](docs/PRIVACY.md).

## Build

Requirements: Rust, Node 20+, Tauri v2 CLI, plus system deps (`libtesseract`, `libpipewire`, `gtk3`, `webkit2gtk-4.1`).

```sh
pnpm install
pnpm tauri dev
```

See [docs/PACKAGING.md](docs/PACKAGING.md) for AppImage and Debian bundle instructions.

## License

GPL-3.0-or-later (inherited from CircleFlow). See `LICENSE`, `THIRD_PARTY_NOTICES.txt`, `THIRD_PARTY_LICENSES`.
