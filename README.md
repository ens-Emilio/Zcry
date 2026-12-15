<div align="center">

# Zcry

**Zcry — Circle, capture, and search anything on your Linux screen**

Version `0.1.2`

</div>

[Circle to Search](https://search.google/ways-to-search/circle-to-search/) from Android, now on your Linux desktop.
Fork of [CircleFlow](https://github.com/keekyslusus/CircleFlow) (Windows/WPF, up to 0.5.6 feature parity) rebuilt for Linux with Tauri + Svelte.

Press a shortcut, circle or select any area, and search it with Google Lens, Yandex Images, Pinterest or trace.moe. Recognize music with Shazam, read QR codes, translate on-screen text or images, and query text selections directly.

## Status

Active Linux release (`v0.1.2`). See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for system design, [docs/PACKAGING.md](docs/PACKAGING.md) for builds, [docs/PRIVACY.md](docs/PRIVACY.md) for privacy and data handling, and [docs/PLANO_EVOLUCAO.md](docs/PLANO_EVOLUCAO.md) for the 10-wave roadmap.

[![Languages](https://img.shields.io/github/languages/top/ens-Emilio/Zcry)](https://github.com/ens-Emilio/Zcry)

## Features (v0.1.2)

- **Selection & Overlay**: Freehand lasso and rectangular selection with live dimensions, post-selection move/resize handles, aspect ratio locks (`1:1`, `4:3`, `16:9`), keyboard pixel nudge, delayed/repeat/window/monitor capture, and capture diagnostics.
- **Image Editing & Export**: Repositionable vector annotations, opaque redaction masks with local PII detection, step markers, rotate/flip, 4-corner perspective warp, before/after comparison, native PNG/JPEG/WebP export, PDF (image, searchable, bilingual, multipage), and Markdown export.
- **Visual Search, OCR & Translation**: Per-capture OCR languages, preprocessing & deskew, table CSV/TSV extraction, indent-preserving code copy, confidence review, aligned bilingual translation, personal glossary, translation memory, offline LibreTranslate/`argos-translate`/`trans`, system TTS (`spd-say`/`espeak-ng`), and per-provider privacy policies.
- **Local Library & Workflows**: Opt-in searchable local library (tags, collections, favorites, trash, retention, dHash similarity, backup/restore), configurable quick actions, capture recipes, `Ctrl+K` command palette, high-contrast/reduced-motion/UI scale accessibility, and `en`/`pt-BR` i18n.
- **Codes, Media & Linux Integration**: Multi-code & linear barcode scanning, structured QR preview & generator, PipeWire audio source selector & audio file recognition, music favorites/tags/CSV/M3U export, CLI (`--open`, `--capture`, `--ocr`, `--music`, `--action`), native session D-Bus service (`zbus`), Flatpak/RPM manifests, and Dolphin service menu.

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
