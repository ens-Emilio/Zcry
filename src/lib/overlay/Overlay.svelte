<script lang="ts">
  import LassoOverlay from "$lib/overlay/LassoOverlay.svelte";
  import TextOverlay from "../../pages/TextOverlay.svelte";
  import { createFullScreenSelection } from "$lib/overlay/lasso.ts";
  import {
    accentCssValue,
    overlaySession,
    resolveAccentColors,
    settings,
    showToast,
    toast,
  } from "$lib/stores/index.svelte";
  import { backend } from "$lib/ipc.ts";
  import { listen } from "@tauri-apps/api/event";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount, tick } from "svelte";
  import { playSound } from "$lib/sound.ts";

  function withTimeout<T>(p: Promise<T>, ms: number, label: string): Promise<T> {
    return Promise.race([
      p,
      new Promise<never>((_, rej) =>
        setTimeout(() => rej(new Error(`${label} timed out (${ms / 1000}s)`)), ms)
      ),
    ]) as Promise<T>;
  }

  // Overlay is born visible (maximized) by config; we hide it with CSS.
  let isVisible = $state(false);
  // "lasso" = drawing; "crop" = focused crop shown with the action toolbar.
  // "text" = selectable words over the OCR crop.
  let mode = $state<"lasso" | "crop" | "text" | null>(null);
  let detectedKind = $state<"image" | "text" | "qr">("image");
  let searchProvider = $state(settings.searchProviderId);
  let searchMenuOpen = $state(false);
  let textMenuOpen = $state(false);
  let translateMenuOpen = $state(false);
  let translationResult = $state<string | null>(null);
  let askAiOpen = $state(false);
  let askAiQuery = $state("");
  let askAiBusy = $state(false);
  let aiResult = $state<string | null>(null);
  let askAiInput: HTMLInputElement | undefined = $state();
  let unlistenToggle: UnlistenFn | null = null;
  let selectedOcrWord = $state<string | null>(null);
  let unlistenFrame: UnlistenFn | null = null;
  let unlistenHotkey: UnlistenFn | null = null;

  let accentCss = $derived(accentCssValue(settings.useSystemAccent));
  let accentColors = $derived(resolveAccentColors(settings.useSystemAccent));

  $effect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.style.setProperty("--zf-accent", accentCss);
    }
  });

  async function refreshSettings() {
    try {
      const data = await backend.getSettings();
      Object.assign(settings, data);
      searchProvider = settings.searchProviderId;
    } catch {
      // Keep current in-memory defaults if backend settings cannot be read.
    }
  }

  function resetOverlayState() {
    mode = null;
    detectedKind = "image";
    searchMenuOpen = false;
    textMenuOpen = false;
    translateMenuOpen = false;
    translationResult = null;
    askAiOpen = false;
    askAiQuery = "";
    askAiBusy = false;
    aiResult = null;
    selectedOcrWord = null;
    overlaySession.ocrWords = [];
    overlaySession.croppedDataUrl = null;
    overlaySession.selectionBounds = null;
    overlaySession.lassoPolygon = null;
  }

  function handleKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "a") {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA") return;
      if (!isVisible || mode !== null) return;
      e.preventDefault();
      const { bounds, path } = createFullScreenSelection(window.innerWidth, window.innerHeight);
      playSound("selection_done");
      void onComplete(bounds, path);
      return;
    }

    if (e.key !== "Escape") return;
    if (aiResult) {
      e.stopPropagation();
      aiResult = null;
    } else if (askAiOpen) {
      e.stopPropagation();
      askAiOpen = false;
    } else if (translationResult) {
      e.stopPropagation();
      translationResult = null;
    } else {
      void backend.closeOverlay();
    }
  }

  function handleDocumentClick(e: MouseEvent) {
    const target = e.target as HTMLElement | null;
    if (!target?.closest(".search-dropdown")) {
      searchMenuOpen = false;
      textMenuOpen = false;
      translateMenuOpen = false;
    }
  }

  function handleToggle(e: { payload: string }) {
    const dataUrl = e.payload;
    void backend.debugLog(`toggle-overlay len=${dataUrl?.length ?? 0}`);
    isVisible = !!dataUrl;
    resetOverlayState();
    if (!dataUrl) {
      overlaySession.screenshotDataUrl = null;
      return;
    }
    void refreshSettings();
    playSound("overlay_opened");
    overlaySession.screenshotDataUrl = dataUrl;
    setTimeout(async () => {
      if (overlaySession.screenshotDataUrl) return;
      try {
        const pending = await invoke<string | null>("get_pending_frame");
        if (pending) overlaySession.screenshotDataUrl = pending;
      } catch {
        // The overlay can close while the recovery request is in flight.
      }
    }, 300);
  }

  onMount(() => {
    void (async () => {
      void backend.debugLog("Overlay mounted");
      await refreshSettings();
      try {
        const win = getCurrentWindow();
        const visible = await win.isVisible();
        void backend.debugLog(`recovery: visible=${visible}`);
        if (visible) {
          const pending = await invoke<string | null>("get_pending_frame");
          if (pending) {
            resetOverlayState();
            isVisible = true;
            overlaySession.screenshotDataUrl = pending;
          }
        }
      } catch (e) {
        console.error("[zf] recovery failed", e);
      }
      unlistenFrame = await listen<string>("zeroflow://overlay-frame", (e) => {
        overlaySession.screenshotDataUrl = e.payload;
      });
      unlistenHotkey = await listen("zeroflow://hotkey", () => {
        void backend.closeOverlay();
      });
      window.addEventListener("keydown", handleKeydown);
      window.addEventListener("click", handleDocumentClick);
      const registerToggleListener = async () => {
        if (unlistenToggle) unlistenToggle();
        unlistenToggle = await listen<string>("zeroflow://toggle-overlay", handleToggle);
      };
      await registerToggleListener();
    })();

    return () => {
      if (unlistenToggle) unlistenToggle();
      if (unlistenFrame) unlistenFrame();
      if (unlistenHotkey) unlistenHotkey();
      window.removeEventListener("keydown", handleKeydown);
      window.removeEventListener("click", handleDocumentClick);
    };
  });

  async function onComplete(
    bounds: { x: number; y: number; width: number; height: number },
    path: { x: number; y: number }[]
  ) {
    selectedOcrWord = null;
    overlaySession.ocrWords = [];
    translationResult = null;
    aiResult = null;
    askAiOpen = false;
    overlaySession.croppedDataUrl = null;
    overlaySession.lassoPolygon = path;
    overlaySession.selectionBounds = bounds;
    let jpeg: string;
    try {
      jpeg = await backend.cropSelection(path);
    } catch (e) {
      showToast(`Crop failed: ${e}`, true);
      return;
    }
    // Show the focused crop with the action toolbar; the user picks what
    // to do with it (search, copy, save) before the overlay goes away.
    overlaySession.croppedDataUrl = `data:image/jpeg;base64,${jpeg}`;
    detectedKind = "image";
    mode = "crop";
    void backend.debugLog(`crop done, mode=crop, jpeg=${jpeg.length} b64, visible=${isVisible}`);
    void detectCropContent(jpeg);
  }

  async function detectCropContent(jpeg: string) {
    const targetUrl = `data:image/jpeg;base64,${jpeg}`;
    try {
      const [qr, ocrResult] = await Promise.all([
        settings.scanQrCodes ? backend.scanQr(jpeg).catch(() => null) : Promise.resolve(null),
        backend.ocr(jpeg, settings.ocrLanguageTag || "eng").catch(() => null),
      ]);
      if (overlaySession.croppedDataUrl !== targetUrl) return;
      if (qr) {
        detectedKind = "qr";
        return;
      }
      const words = ocrResult?.words ?? [];
      if (words.length > 0) {
        overlaySession.ocrWords = words;
        const totalChars = words.reduce((acc, w) => acc + w.text.trim().length, 0);
        if (words.length >= 3 || totalChars >= 15) {
          detectedKind = "text";
        }
      }
    } catch {
      // keep default "image"
    }
  }

  async function onOcrText() {
    void backend.debugLog("Text chip clicked");
    playSound("tap");
    const jpeg = overlaySession.croppedDataUrl?.split(",")[1];
    if (!jpeg) return;
    try {
      const doc = await withTimeout(backend.ocr(jpeg, settings.ocrLanguageTag), 15_000, "OCR");
      void backend.debugLog(`OCR: ${doc.words.length} words`);
      if (doc.words.length === 0) {
        showToast("No text found");
        return;
      }
      const text = doc.words.map((w) => w.text).join(" ");
      void navigator.clipboard.writeText(text).catch(() => {});
      showToast(`Copied: ${text.slice(0, 60)}${text.length > 60 ? "…" : ""}`);
      overlaySession.ocrWords = doc.words;
    } catch (e) {
      void backend.debugLog(`OCR error: ${String(e)}`);
      showToast(`OCR failed: ${e}`, true);
    }
  }

  async function onOcrSearchText() {
    playSound("tap");
    // If a word was selected via hit-test, search it; otherwise search
    // the whole recognized text.
    const query =
      selectedOcrWord ??
      (overlaySession.ocrWords ?? []).map((w) => w.text).join(" ").trim();
    if (!query) {
      showToast("No text; run Text first", true);
      return;
    }
    try {
      await withTimeout(
        backend.openSearch(query, searchProvider, settings.textSearchEngineId),
        10_000,
        "Search"
      );
      showToast(`Searching: ${query.slice(0, 60)}`);
    } catch (e) {
      showToast(`Search failed: ${e}`, true);
    }
  }

  async function onOcrTranslate() {
    playSound("tap");
    const jpeg = overlaySession.croppedDataUrl?.split(",")[1];
    if (!jpeg) return;
    const text = (overlaySession.ocrWords ?? []).map((w) => w.text).join(" ").trim();
    if (!text) {
      showToast("No text; run Text first", true);
      return;
    }
    const targetLang = settings.translationTargetLanguage || settings.targetLang;
    try {
      const result = await withTimeout(
        backend.translateText(text, targetLang),
        15_000,
        "Translate"
      );
      const translated = result.translatedText.trim();
      if (!translated) {
        showToast("Translation returned no text", true);
        return;
      }
      translationResult = translated;
      void navigator.clipboard.writeText(translated).catch(() => {});
      showToast(`Translated and copied: ${translated.slice(0, 60)}`);
    } catch (e) {
      showToast(`Translation failed: ${e}`, true);
    }
  }

  async function onOcrTranslateImage() {
    playSound("tap");
    const jpeg = overlaySession.croppedDataUrl?.split(",")[1];
    if (!jpeg) return;
    const targetLang = settings.translationTargetLanguage || settings.targetLang;
    try {
      const result = await withTimeout(
        backend.translateImage(jpeg, targetLang),
        25_000,
        "Image translate"
      );
      const translatedB64 = result.translatedPngBase64;
      void backend.debugLog(`translate image ok, ${translatedB64.length} b64 chars`);
      // Replace the crop preview with the translated image.
      overlaySession.croppedDataUrl = `data:image/png;base64,${translatedB64}`;
      showToast("Translated image ready (preview updated)");
    } catch (e) {
      showToast(`Translation failed: ${e}`, true);
    }
  }

  async function toggleAskAi() {
    playSound("tap");
    askAiOpen = !askAiOpen;
    if (askAiOpen) {
      await tick();
      askAiInput?.focus();
    }
  }

  async function onAskAiSubmit(e: SubmitEvent) {
    e.preventDefault();
    const query = askAiQuery.trim();
    if (!query || askAiBusy) return;
    playSound("tap");
    askAiBusy = true;
    try {
      const response = await withTimeout(backend.askAiText(query), 25_000, "Ask AI");
      if (typeof response === "string" && response.trim()) {
        aiResult = response.trim();
      } else if (response && typeof response === "object") {
        const text =
          (typeof response.answer === "string" && response.answer.trim()) ||
          (typeof response.text === "string" && response.text.trim()) ||
          "";
        if (text) {
          aiResult = text;
        } else {
          showToast("Opened AI Mode");
        }
      } else {
        showToast("Opened AI Mode");
      }
    } catch (err) {
      showToast(`AI Mode failed: ${err}`, true);
    } finally {
      askAiBusy = false;
    }
  }

  let musicBusy = $state(false);
  let musicUnlisten: (() => void) | null = null;
  async function stopMusic() {
    try {
      await backend.stopMusicRecognition();
      showToast("Music listening stopped");
    } catch (e) {
      showToast(`Could not stop music listening: ${e}`, true);
    }
    musicBusy = false;
    try {
      musicUnlisten?.();
    } catch {}
    musicUnlisten = null;
  }

  async function onMusic() {
    playSound("tap");
    if (musicBusy) {
      await stopMusic();
      return;
    }
    musicBusy = true;
    try {
      void backend.debugLog("Music chip clicked");
      showToast("Listening... keep music playing (12s)");
      let keepAlive: ReturnType<typeof setInterval> | null = null;
      const unlisten = await listen<Record<string, unknown>>("zeroflow://music-result", (e) => {
        const r = e.payload;
        void backend.debugLog(`Music result: ${JSON.stringify(r)}`);
        if (keepAlive) {
          clearInterval(keepAlive);
          keepAlive = null;
        }
        musicBusy = false;
        try {
          unlisten();
          musicUnlisten = null;
        } catch {}
        if (r.status === "stub_ok") {
          showToast(`Capture OK rms=${((r.rms as number) ?? 0).toFixed(4)}; Shazam next build`);
        } else if (r.status === "matched") {
          const rec = (r.recognition ?? r.track) as {
            title?: string;
            artist?: string;
            share_url?: string;
          };
          showToast(`Matched: ${rec?.title ?? "?"} - ${rec?.artist ?? "?"}`);
          if (rec?.share_url) void backend.openUrl(rec.share_url).catch(() => {});
        } else if (r.status === "no_audio") {
          showToast("No audio captured (is music playing?)", true);
        } else if (r.status === "no_match") {
          showToast("No match; try louder / longer", true);
        } else if (r.status === "rate_limited") {
          showToast("Shazam rate-limited, retry later", true);
        } else {
          showToast((r.error as string) ?? "Music error", true);
        }
      });
      musicUnlisten = unlisten;
      await backend.startMusicRecognition();
    } catch (e) {
      void backend.debugLog(`Music error: ${String(e)}`);
      showToast(String(e), true);
      musicBusy = false;
      try {
        musicUnlisten?.();
      } catch {}
      musicUnlisten = null;
    }
  }

  async function onOcrSelect() {
    playSound("tap");
    if (!overlaySession.ocrWords || overlaySession.ocrWords.length === 0) {
      showToast("No OCR data; run Text first", true);
      return;
    }
    mode = "text";
  }

  function selectProvider(id: string) {
    playSound("tap");
    searchProvider = id;
    settings.searchProviderId = id;
    searchMenuOpen = false;
    void onSearchProvider();
  }

  async function onSearchProvider() {
    const jpeg = overlaySession.croppedDataUrl?.split(",")[1];
    if (!jpeg) return;
    void backend.debugLog(`search via ${searchProvider}, jpeg=${jpeg.length} b64`);
    try {
      await withTimeout(
        backend.searchVisual(searchProvider, jpeg),
        25_000,
        `Search (${searchProvider})`
      );
      showToast(`Searching via ${searchProvider}...`);
    } catch (e) {
      showToast(`Search failed: ${e}`, true);
    }
  }

  async function onOcrWordSearch(word: string) {
    selectedOcrWord = word;
    void backend.debugLog(`selected OCR word: ${word}`);
    try {
      await withTimeout(
        backend.openSearch(word, searchProvider, settings.textSearchEngineId),
        10_000,
        "Search"
      );
      showToast(`Searching: ${word}`);
    } catch (e) {
      showToast(`Search failed: ${e}`, true);
    }
  }

  async function onScanQr() {
    playSound("tap");
    const jpeg = overlaySession.croppedDataUrl?.split(",")[1];
    if (!jpeg) {
      void backend.debugLog("QR: no croppedDataUrl");
      return;
    }
    void backend.debugLog(`QR: invoking scan_qr, ${jpeg.length} b64 chars`);
    try {
      const qr = await withTimeout(backend.scanQr(jpeg), 10_000, "QR");
      void backend.debugLog(`QR: scan returned ${JSON.stringify(qr)}`);
      if (qr) {
        showToast(`QR: ${qr.text.slice(0, 60)}`);
        void backend.debugLog(`QR found: ${qr.text}`);
        if (/^https?:\/\//.test(qr.text)) {
          // Open the decoded URL in the default browser.
          void backend.openUrl(qr.text).catch((e) =>
            console.error("[zf] open url failed", e)
          );
        }
      } else {
        showToast("No QR code found");
      }
    } catch (e) {
      void backend.debugLog(`QR scan error: ${String(e)}`);
      showToast(`QR scan failed: ${e}`, true);
    }
  }

  function onCopyImage() {
    playSound("tap");
    const jpeg = overlaySession.croppedDataUrl?.split(",")[1];
    if (!jpeg) return;
    void backend.copyImage(jpeg).catch((e) => console.error("[zf] copy failed", e));
    showToast("Copied to clipboard");
  }

  async function onSaveImage() {
    playSound("tap");
    const jpeg = overlaySession.croppedDataUrl?.split(",")[1];
    if (!jpeg) return;
    try {
      const path = await backend.saveImage(jpeg);
      showToast(path ? `Saved to ${path}` : "Save failed", !path);
    } catch (e) {
      showToast(`Save failed: ${e}`, true);
    }
  }

  function onCloseCrop() {
    playSound("tap");
    void backend.closeOverlay();
  }

  function onCancel() {
    playSound("tap");
    void backend.closeOverlay();
  }
</script>

{#if isVisible}
  <div class="overlay-container" style="--zf-accent: {accentCss};">
    {#if overlaySession.screenshotDataUrl}
      <img class="backdrop" src={overlaySession.screenshotDataUrl} alt="" />
    {/if}
    <div class="dim"></div>
    {#if mode === "crop" && overlaySession.croppedDataUrl}
      <div class="crop-panel">
        <img class="crop-preview" src={overlaySession.croppedDataUrl} alt="Selection" />
        {#if translationResult}
          <section class="result-card" aria-live="polite" aria-label="Translation result">
            <div class="result-heading">
              <h2>Translation</h2>
              <button
                class="result-close"
                type="button"
                aria-label="Close translation"
                onclick={() => (translationResult = null)}
              >
                ×
              </button>
            </div>
            <p>{translationResult}</p>
          </section>
        {/if}
        {#if aiResult}
          <section class="result-card" aria-live="polite" aria-label="AI Mode result">
            <div class="result-heading">
              <h2>AI Mode</h2>
              <button
                class="result-close"
                type="button"
                aria-label="Close AI result"
                onclick={() => (aiResult = null)}
              >
                ×
              </button>
            </div>
            <p>{aiResult}</p>
          </section>
        {/if}
        {#if askAiOpen}
          <form class="ask-ai-bar" onsubmit={onAskAiSubmit}>
            <input
              bind:this={askAiInput}
              class="ask-ai-input"
              type="text"
              bind:value={askAiQuery}
              placeholder="Ask AI..."
              aria-label="Ask AI question"
              disabled={askAiBusy}
            />
            <button
              class="chip primary ask-ai-submit"
              type="submit"
              disabled={askAiBusy || !askAiQuery.trim()}
            >
              {askAiBusy ? "Asking..." : "Ask"}
            </button>
          </form>
        {/if}
        <div class="crop-toolbar" role="toolbar" aria-label="Selection actions">
          <div class="search-dropdown">
            <button
              class="chip"
              class:primary={detectedKind === "image"}
              type="button"
              onclick={(e) => {
                e.stopPropagation();
                searchMenuOpen = !searchMenuOpen;
                textMenuOpen = false;
                translateMenuOpen = false;
              }}
            >
              Search <span class="caret">▾</span>
            </button>
            {#if searchMenuOpen}
              <div class="search-menu open">
                <button class="menu-item" onclick={() => selectProvider("googlelens")}>
                  <span class="menu-icon">🌐</span> Google Lens
                </button>
                <button class="menu-item" onclick={() => selectProvider("yandeximages")}>
                  <span class="menu-icon">🖼️</span> Yandex Images
                </button>
                <button class="menu-item" onclick={() => selectProvider("pinterest")}>
                  <span class="menu-icon">📌</span> Pinterest
                </button>
                <button class="menu-item" onclick={() => selectProvider("tracemoe")}>
                  <span class="menu-icon">🔍</span> trace.moe (Anime)
                </button>
              </div>
            {/if}
          </div>
          <div class="search-dropdown">
            <button
              class="chip"
              class:primary={detectedKind === "text"}
              type="button"
              onclick={(e) => {
                e.stopPropagation();
                textMenuOpen = !textMenuOpen;
                searchMenuOpen = false;
                translateMenuOpen = false;
              }}
            >
              Text <span class="caret">▾</span>
            </button>
            {#if textMenuOpen}
              <div class="search-menu open">
                <button
                  class="menu-item"
                  onclick={() => {
                    textMenuOpen = false;
                    void onOcrText();
                  }}
                >
                  <span class="menu-icon">📋</span> Copy text (OCR)
                </button>
                <button
                  class="menu-item"
                  onclick={() => {
                    textMenuOpen = false;
                    void onOcrSelect();
                  }}
                >
                  <span class="menu-icon">🔤</span> Select words
                </button>
                <button
                  class="menu-item"
                  onclick={() => {
                    textMenuOpen = false;
                    void onOcrSearchText();
                  }}
                >
                  <span class="menu-icon">🔎</span> Search text
                </button>
              </div>
            {/if}
          </div>
          <div class="search-dropdown">
            <button
              class="chip"
              type="button"
              onclick={(e) => {
                e.stopPropagation();
                translateMenuOpen = !translateMenuOpen;
                searchMenuOpen = false;
                textMenuOpen = false;
              }}
            >
              Translate <span class="caret">▾</span>
            </button>
            {#if translateMenuOpen}
              <div class="search-menu open">
                <button
                  class="menu-item"
                  onclick={() => {
                    translateMenuOpen = false;
                    void onOcrTranslate();
                  }}
                >
                  <span class="menu-icon">📝</span> Text (LibreTranslate)
                </button>
                <button
                  class="menu-item"
                  onclick={() => {
                    translateMenuOpen = false;
                    void onOcrTranslateImage();
                  }}
                >
                  <span class="menu-icon">🖼️</span> Image (Google)
                </button>
              </div>
            {/if}
          </div>
          <button class="chip" class:active={askAiOpen} onclick={toggleAskAi}>Ask AI</button>
          <button class="chip" class:active={musicBusy} onclick={onMusic}>
            {musicBusy ? "Stop" : "Music"}
          </button>
          <button class="chip" class:primary={detectedKind === "qr"} onclick={onScanQr}>QR</button>
          <button class="chip" onclick={onCopyImage}>Copy</button>
          <button class="chip" onclick={onSaveImage}>Save</button>
          <button class="chip close-chip" onclick={onCloseCrop} aria-label="Close" title="Close (Esc)">✕</button>
        </div>
      </div>
    {:else if mode === "text"}
      <TextOverlay
        words={overlaySession.ocrWords}
        imageDataUrl={overlaySession.croppedDataUrl ?? ""}
        onClose={onCloseCrop}
        onSearch={onOcrWordSearch}
      />
    {:else}
      <LassoOverlay
        {onComplete}
        {onCancel}
        zoomEnabled={settings.overlayZoom}
        penEnabled={settings.overlayPenEnabled}
        strokeColor={accentColors.stroke}
        fillColor={accentColors.fill}
        sourceDataUrl={overlaySession.screenshotDataUrl ?? ""}
        minDiagonalPx={settings.lassoMinDiagonalPx}
      />
    {/if}
  </div>
{/if}

{#if toast.visible}
  <div class="toast" class:error={toast.isError}>{toast.message}</div>
{/if}

<style>
  .overlay-container {
    position: fixed;
    inset: 0;
    cursor: crosshair;
  }
  .backdrop {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    user-select: none;
    pointer-events: none;
    z-index: 0;
  }
  /* Dim layer sits above the screenshot so capture mode is visibly active. */
  .dim {
    position: fixed;
    inset: 0;
    background: rgba(20, 20, 20, 0.45);
    pointer-events: none;
    z-index: 1;
  }
  .result-card {
    width: min(60vw, 720px);
    max-height: 24vh;
    overflow: auto;
    padding: 14px 16px;
    border: 1px solid rgba(255, 255, 255, 0.3);
    border-radius: 10px;
    background: rgba(30, 30, 32, 0.94);
    color: #f2f2f4;
    box-shadow: 0 8px 28px rgba(0, 0, 0, 0.45);
  }
  .result-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .result-heading h2 {
    margin: 0;
    font-size: 15px;
  }
  .result-card p {
    margin: 8px 0 0;
    white-space: pre-wrap;
    line-height: 1.45;
  }
  .result-close {
    border: 0;
    background: transparent;
    color: inherit;
    font-size: 20px;
    line-height: 1;
    cursor: pointer;
  }
  .crop-panel {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 18px;
    cursor: default;
  }
  @keyframes selection-glow {
    0%, 100% {
      box-shadow:
        0 12px 48px rgba(0, 0, 0, 0.7),
        0 0 18px color-mix(in srgb, var(--zf-accent, #4285f4) 42%, transparent);
    }
    50% {
      box-shadow:
        0 12px 48px rgba(0, 0, 0, 0.7),
        0 0 28px color-mix(in srgb, var(--zf-accent, #4285f4) 72%, transparent);
    }
  }
  .crop-preview {
    max-width: 60vw;
    max-height: 60vh;
    border-radius: 10px;
    border: 1.5px solid color-mix(in srgb, var(--zf-accent, #4285f4) 75%, transparent);
    animation: selection-glow 2.4s ease-in-out infinite;
  }
  .ask-ai-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px 6px 14px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--zf-accent, #4285f4) 55%, rgba(255, 255, 255, 0.25));
    background: rgba(24, 24, 28, 0.92);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
    width: min(440px, 82vw);
  }
  .ask-ai-input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: #f2f2f4;
    font: 14px system-ui, sans-serif;
    outline: none;
  }
  .ask-ai-input::placeholder {
    color: rgba(242, 242, 244, 0.55);
  }
  .ask-ai-submit {
    padding: 6px 14px;
  }
  .crop-toolbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    border-radius: 999px;
    background: rgba(20, 20, 24, 0.88);
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    max-width: min(86vw, 720px);
  }
  .chip {
    padding: 7px 13px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.18);
    background: rgba(36, 36, 40, 0.9);
    color: #f2f2f4;
    font-size: 13px;
    line-height: 1.2;
    white-space: nowrap;
    cursor: pointer;
  }
  .close-chip {
    padding: 7px 10px;
    color: rgba(242, 242, 244, 0.78);
  }
  .chip:hover {
    background: rgba(60, 60, 64, 0.9);
  }
  .chip:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .chip.active {
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 24%, rgba(30, 30, 32, 0.9));
    border-color: var(--zf-accent, #4285f4);
  }
  .chip.primary {
    background: var(--zf-accent, #4285f4);
    border-color: var(--zf-accent, #4285f4);
    color: white;
  }
  .chip.primary:hover:not(:disabled) {
    filter: brightness(0.92);
  }
  .search-dropdown {
    position: relative;
    display: inline-flex;
    align-items: center;
  }
  .search-dropdown .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .search-menu {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 0;
    background: rgba(24, 24, 28, 0.98);
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: 10px;
    padding: 6px;
    min-width: 190px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.65);
    z-index: 100;
  }
  .menu-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 10px 12px;
    border: none;
    background: transparent;
    color: #f2f2f4;
    font: 14px system-ui, sans-serif;
    text-align: left;
    border-radius: 6px;
    cursor: pointer;
  }
  .menu-item:hover {
    background: rgba(60, 60, 64, 0.9);
  }
  .menu-icon {
    font-size: 16px;
  }
  .toast {
    position: fixed;
    bottom: 32px;
    left: 50%;
    transform: translateX(-50%);
    padding: 10px 18px;
    border-radius: 8px;
    background: rgba(30, 30, 30, 0.92);
    color: #eee;
    font: 14px system-ui, sans-serif;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.4);
    transition: opacity 0.2s;
    z-index: 40;
  }
  .toast.error {
    background: rgba(80, 20, 20, 0.92);
  }
  :global(:focus-visible) {
    outline: 2px solid var(--zf-accent, #4285f4);
    outline-offset: 2px;
  }
</style>
