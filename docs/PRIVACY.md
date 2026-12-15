# Zcry Privacy Policy and Data Handling

Zcry (Circle, capture, and search anything on your Linux screen) is designed to keep screen captures, text recognition, and configuration on your Linux machine by default. Network requests are only made when you explicitly trigger an online action (such as visual search, cloud translation, or music recognition).

## 1. Screen Captures and Images

- **In-memory overlay session:** When you press the capture hotkey, Zcry requests a single screenshot through `xdg-desktop-portal` (`ashpd`). The captured frame is held in memory (`LAST_FRAME` in `src-tauri/src/capture.rs`) and passed to the local overlay window only for the active session.
- **No automatic disk persistence by default:** Zcry does not save screenshots or cropped selections to disk unless you opt in to the **Local Capture Library** (`$XDG_DATA_HOME/zeroflow/library` or a user-chosen folder).
- **Explicit user actions & redaction:** Images are written to disk or clipboard only when you choose **Save** (PNG/JPEG/WebP/PDF/Markdown) or **Copy** (`wl-copy` on Wayland, `xclip` fallback on X11). Opaque redaction masks overwrite underlying pixels before export or upload.

## 2. Offline Local Processing

The following features run 100% locally on your device without sending data over the network:

- **OCR (Text Recognition):** Powered locally by Tesseract (`leptess` in `src-tauri/src/ocr.rs`). Cropped regions are processed on-device.
- **QR Code Scanning:** Powered locally by `rxing` (`src-tauri/src/qr.rs`). Decoded URLs are only opened if you click the QR chip.
- **Selection, Zoom, and Annotation:** Lasso/pen drawing, `Ctrl+A` selection, and canvas zoom run entirely inside the local overlay window.

## 3. Opt-In Cloud Features

Zcry never uploads images, text, or audio in the background. External requests occur only when you click a cloud-backed action:

| Feature | Destination | Data Sent | Notes |
|---|---|---|---|
| **Google Lens (Visual Search / OCR)** | `lens.google.com` | Cropped JPEG selection | Opens the resulting Lens search URL in your default browser (`xdg-open`). |
| **Yandex Images** | `0x0.st`, then `yandex.com` | Cropped JPEG selection | Uploads the crop to the anonymous temporary host `0x0.st` (no account or key; files expire after ~30 days of inactivity) to obtain a URL for Yandex search. |
| **Pinterest Visual Search** | `0x0.st`, then `pinterest.com` | Cropped JPEG selection | Same temporary `0x0.st` image URL handoff to Pinterest visual search in your browser. |
| **trace.moe (Anime Search)** | `api.trace.moe` | Cropped JPEG selection | Sent directly as multipart form data (uses `TRACE_MOE_API_KEY` from environment if set). |
| **Image Translation** | `translate.google.com` | Cropped PNG selection + target language | Uses a temporary hidden webview to sign the request challenge, then posts to Google's image translation endpoint. |
| **Text Translation** | `libretranslate.com` (or `LIBRETRANSLATE_URL`) | Recognized/selected text + target language | Sends plain text to LibreTranslate. You can point `LIBRETRANSLATE_URL` to a self-hosted instance. |
| **Text / AI Search** | Selected search engine | Recognized/selected text | Opens the query URL in your default browser (Google, Bing, DuckDuckGo, Kagi, Qwant, Startpage, or matching visual provider). |
| **Music Recognition (Shazam)** | `amp.shazam.com` | Audio fingerprint hash + simulated coordinates | Captures system monitor audio locally via PipeWire (`parec` / `pw-record`), computes an acoustic peak signature locally, and sends only the fingerprint hash (never raw audio), a random UUID pair, and fixed simulated location metadata. |

## 4. Local Settings and History Storage

- **Settings:** Stored locally as JSON at `$XDG_CONFIG_HOME/zeroflow/settings.json` (typically `~/.config/zeroflow/settings.json`).
- **Music History:** When `saveMusicHistory` is enabled, matched track metadata (title, artist, album, cover URL, Shazam URL, timestamp) is stored locally at `$XDG_CONFIG_HOME/zeroflow/music_history.json`, pruned by `musicHistoryRetentionDays` (default 28 days, max 100 entries), and can be cleared at any time from the Music window.

## 5. Telemetry and Updates

- **No telemetry or analytics:** Zcry collects no usage telemetry, crash reports, or tracking identifiers.
- **No background auto-updater:** Releases are distributed as AppImage and Debian packages without a silent updater daemon.
