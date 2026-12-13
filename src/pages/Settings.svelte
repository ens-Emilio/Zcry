<script lang="ts">
  import { onDestroy } from "svelte";
  import { accentCssValue, settings } from "../lib/stores/index.svelte.ts";
  import { backend } from "../lib/ipc.ts";
  import Onboarding from "../lib/overlay/Onboarding.svelte";

  let loaded = $state(false);
  let savedToast = $state(false);
  let showOnboarding = $state(false);
  let recordingHotkey = $state(false);
  let hotkeyError = $state<string | null>(null);
  let saveTimer: ReturnType<typeof setTimeout> | undefined;

  let accentCss = $derived(accentCssValue(settings.useSystemAccent));

  $effect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.style.setProperty("--zf-accent", accentCss);
    }
  });

  const translationLanguages = [
    { code: "en", name: "English (en)" },
    { code: "pt", name: "Portuguese (pt)" },
    { code: "es", name: "Spanish (es)" },
    { code: "fr", name: "French (fr)" },
    { code: "de", name: "German (de)" },
    { code: "ja", name: "Japanese (ja)" },
    { code: "ko", name: "Korean (ko)" },
    { code: "zh", name: "Chinese (zh)" },
    { code: "it", name: "Italian (it)" },
    { code: "ru", name: "Russian (ru)" },
  ];

  $effect(() => {
    void backend.getSettings().then((data) => {
      Object.assign(settings, data);
      if (
        !data.translationTargetLanguage &&
        typeof data.targetLang === "string" &&
        data.targetLang
      ) {
        const short = data.targetLang.split("-")[0]?.toLowerCase() ?? "";
        if (translationLanguages.some((l) => l.code === short)) {
          settings.translationTargetLanguage = short;
        }
      }
      loaded = true;
    });
  });

  function save() {
    void backend.setSettings({ ...settings }).then(() => {
      savedToast = true;
      clearTimeout(saveTimer);
      saveTimer = setTimeout(() => (savedToast = false), 1500);
    });
  }

  function finishOnboarding() {
    showOnboarding = false;
    settings.onboardingCompleted = true;
    save();
  }

  function onTranslationLanguageChange() {
    settings.targetLang = settings.translationTargetLanguage;
    save();
  }

  async function toggleHotkeysPaused(paused: boolean) {
    settings.hotkeysPaused = paused;
    hotkeyError = null;
    try {
      await backend.setHotkeysPaused(paused);
    } catch (err) {
      hotkeyError = String(err);
    }
    save();
  }

  const MODIFIER_KEYS = new Set(["Control", "Shift", "Alt", "Meta", "OS", "Super"]);

  function formatKeyName(e: KeyboardEvent): string | null {
    if (e.code === "PrintScreen" || e.key === "PrintScreen") return "PrintScreen";
    if (MODIFIER_KEYS.has(e.key)) return null;
    if (e.key === " ") return "Space";
    if (e.key.length === 1) return e.key.toUpperCase();
    if (/^F\d{1,2}$/i.test(e.key)) return e.key.toUpperCase();
    return e.key;
  }

  function buildGesture(e: KeyboardEvent): string | null {
    const key = formatKeyName(e);
    if (!key) return null;
    const parts: string[] = [];
    if (e.ctrlKey) parts.push("Ctrl");
    if (e.altKey) parts.push("Alt");
    if (e.shiftKey) parts.push("Shift");
    if (e.metaKey) parts.push("Super");
    parts.push(key);
    return parts.join("+");
  }

  function handleRecorderKeydown(e: KeyboardEvent) {
    if (!recordingHotkey) return;
    e.preventDefault();
    e.stopPropagation();

    if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      stopHotkeyRecording();
      return;
    }

    const gesture = buildGesture(e);
    if (!gesture) return;
    settings.hotkeyGesture = gesture;
    stopHotkeyRecording();
    save();
  }

  function handleRecorderKeyup(e: KeyboardEvent) {
    if (!recordingHotkey) return;
    // Some desktops/WebKit deliver PrintScreen only on keyup.
    if (e.code !== "PrintScreen" && e.key !== "PrintScreen") return;
    e.preventDefault();
    e.stopPropagation();
    const gesture = buildGesture(e);
    if (!gesture) return;
    settings.hotkeyGesture = gesture;
    stopHotkeyRecording();
    save();
  }

  function startHotkeyRecording() {
    if (recordingHotkey) return;
    recordingHotkey = true;
    hotkeyError = null;
    void backend.setHotkeysPaused(true).catch(() => {});
    window.addEventListener("keydown", handleRecorderKeydown, true);
    window.addEventListener("keyup", handleRecorderKeyup, true);
  }

  function stopHotkeyRecording() {
    if (!recordingHotkey) return;
    recordingHotkey = false;
    window.removeEventListener("keydown", handleRecorderKeydown, true);
    window.removeEventListener("keyup", handleRecorderKeyup, true);
    void backend.setHotkeysPaused(settings.hotkeysPaused).catch(() => {});
  }

  onDestroy(() => {
    stopHotkeyRecording();
    clearTimeout(saveTimer);
  });

  const engines = [
    { id: "matchimagesearch", name: "Match image search" },
    { id: "google", name: "Google" },
    { id: "bing", name: "Bing" },
    { id: "duckduckgo", name: "DuckDuckGo" },
    { id: "kagi", name: "Kagi" },
    { id: "qwant", name: "Qwant" },
    { id: "startpage", name: "Startpage" },
  ];
</script>

<main class="settings" aria-label="ZeroFlow settings" style="--zf-accent: {accentCss};">
  <h1>ZeroFlow Settings</h1>
  {#if !loaded}
    <p class="muted">Loading…</p>
  {:else}
    <section>
      <h2>Hotkey</h2>
      <div class="row">
        <div class="row-label">
          <span>Overlay shortcut</span>
          <small id="hotkey-restart" class="muted">
            {recordingHotkey
              ? "Press shortcut (supports PrintScreen) or Esc to cancel."
              : "Changes take effect after restarting ZeroFlow."}
          </small>
        </div>
        <div class="hotkey-controls">
          <input
            type="text"
            bind:value={settings.hotkeyGesture}
            placeholder="Ctrl+Alt+Z"
            aria-label="Overlay shortcut"
            aria-describedby="hotkey-restart"
            readonly={recordingHotkey}
          />
          <button
            type="button"
            class="secondary record-btn"
            class:recording={recordingHotkey}
            onclick={() => (recordingHotkey ? stopHotkeyRecording() : startHotkeyRecording())}
          >
            {recordingHotkey ? "Cancel" : "Record"}
          </button>
        </div>
      </div>
      <label class="row">
        <span>Pause global hotkeys</span>
        <input
          type="checkbox"
          checked={settings.hotkeysPaused}
          onchange={(e) => void toggleHotkeysPaused(e.currentTarget.checked)}
        />
      </label>
      {#if hotkeyError}
        <p class="error-note">{hotkeyError}</p>
      {/if}
      <label class="row">
        <span>Ignore hotkey while a fullscreen app has focus</span>
        <input type="checkbox" bind:checked={settings.ignoreHotkeyInFullscreen} />
      </label>
    </section>

    <section>
      <h2>Overlay</h2>
      <label class="row">
        <span>UI sounds</span>
        <input type="checkbox" bind:checked={settings.uiSounds} />
      </label>
      <label class="row">
        <span>Scan QR codes automatically</span>
        <input type="checkbox" bind:checked={settings.scanQrCodes} />
      </label>
      <label class="row">
        <span>Zoom while drawing the lasso</span>
        <input type="checkbox" bind:checked={settings.overlayZoom} />
      </label>
      <label class="row">
        <span>Enable overlay pen (Ctrl+drag to draw, Ctrl+Z to undo)</span>
        <input type="checkbox" bind:checked={settings.overlayPenEnabled} />
      </label>
      <label class="row">
        <span>Use system accent color</span>
        <input type="checkbox" bind:checked={settings.useSystemAccent} />
      </label>
      <label class="row">
        <span>Lasso minimum diagonal (px)</span>
        <input type="number" bind:value={settings.lassoMinDiagonalPx} min="1" />
      </label>
    </section>

    <section>
      <h2>Text & Translation</h2>
      <label class="row">
        <span>Use Google Lens OCR</span>
        <input type="checkbox" bind:checked={settings.useGoogleLensOcr} />
      </label>
      <label class="row">
        <span>OCR language (Tesseract tag, e.g. eng, por)</span>
        <input type="text" bind:value={settings.ocrLanguageTag} placeholder="eng" />
      </label>
      <label class="row">
        <span>Translation target language</span>
        <select
          bind:value={settings.translationTargetLanguage}
          onchange={onTranslationLanguageChange}
        >
          {#each translationLanguages as lang}
            <option value={lang.code}>{lang.name}</option>
          {/each}
        </select>
      </label>
      <label class="row">
        <span>Text search engine</span>
        <select bind:value={settings.textSearchEngineId}>
          {#each engines as engine}<option value={engine.id}>{engine.name}</option>{/each}
        </select>
      </label>
    </section>

    <section>
      <h2>Search</h2>
      <label class="row">
        <span>Image search provider</span>
        <select bind:value={settings.searchProviderId}>
          <option value="googlelens">Google Lens</option>
          <option value="yandeximages">Yandex Images</option>
          <option value="tracemoe">trace.moe</option>
          <option value="pinterest">Pinterest</option>
        </select>
      </label>
    </section>

    <section class="preview-section" aria-live="polite">
      <h2>Live preview</h2>
      <div class="preview" class:preview-zoom={settings.overlayZoom}>
        <div class="preview-toolbar">
          <span class="preview-label">Selection actions</span>
          <span class="preview-provider">{settings.searchProviderId}</span>
        </div>
        <div class="preview-canvas">
          <div class="preview-lasso" aria-hidden="true"></div>
          <span class="preview-hint">Drag to select</span>
          {#if settings.overlayZoom}<span class="preview-lens">Zoom</span>{/if}
        </div>
        <div class="preview-meta">
          <span>
            Search: {engines.find((engine) => engine.id === settings.textSearchEngineId)?.name ??
              settings.textSearchEngineId}
          </span>
          <span>Translate: {settings.translationTargetLanguage}</span>
          <span>Minimum: {settings.lassoMinDiagonalPx}px</span>
          <span>{settings.overlayZoom ? "Zoom enabled" : "Zoom disabled"}</span>
        </div>
      </div>
    </section>

    <section>
      <h2>General</h2>
      <label class="row">
        <span>Show onboarding now</span>
        <button
          class="secondary"
          type="button"
          onclick={() => {
            settings.onboardingCompleted = false;
            save();
            showOnboarding = true;
          }}
        >
          Show onboarding
        </button>
      </label>
      <label class="row">
        <span>Keep music history</span>
        <input type="checkbox" bind:checked={settings.saveMusicHistory} onchange={save} />
      </label>
    </section>

    <footer>
      <button onclick={save}>Save</button>
      {#if savedToast}<span class="saved">Saved</span>{/if}
    </footer>
  {/if}
  {#if showOnboarding}
    <Onboarding onDone={finishOnboarding} />
  {/if}
</main>

<style>
  .settings {
    padding: 1.5rem 2rem;
    max-width: 560px;
    font-family: system-ui, sans-serif;
    color: #e4e4e7;
    background: #18181b;
    height: 100vh;
    overflow-y: auto;
    box-sizing: border-box;
  }
  h1 {
    font-size: 1.25rem;
    margin: 0 0 1rem;
  }
  h2 {
    font-size: 0.85rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #a1a1aa;
    margin: 0 0 0.6rem;
  }
  section {
    border-top: 1px solid #27272a;
    padding: 1rem 0;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    padding: 0.35rem 0;
  }
  .row span {
    font-size: 0.9rem;
    min-width: 0;
  }
  .row-label {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
  }
  .hotkey-controls {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-shrink: 0;
  }
  .hotkey-controls input[type="text"] {
    width: 9.5rem;
  }
  input[type="text"],
  input[type="number"],
  select {
    background: #27272a;
    border: 1px solid #3f3f46;
    color: #e4e4e7;
    border-radius: 6px;
    padding: 0.35rem 0.6rem;
    font-size: 0.9rem;
    width: 14rem;
    max-width: 14rem;
    box-sizing: border-box;
  }
  select {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  input[type="number"] {
    width: 6rem;
  }
  input[type="checkbox"] {
    transform: scale(1.15);
    accent-color: var(--zf-accent, #4285f4);
    flex-shrink: 0;
  }
  .preview-section {
    padding-bottom: 0.5rem;
  }
  .preview {
    overflow: hidden;
    border: 1px solid #3f3f46;
    border-radius: 8px;
    background: #111113;
  }
  .preview-toolbar,
  .preview-meta {
    display: flex;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.6rem 0.75rem;
    color: #a1a1aa;
    font-size: 0.75rem;
  }
  .preview-label {
    color: #e4e4e7;
  }
  .preview-provider {
    color: var(--zf-accent, #8ab4f8);
  }
  .preview-canvas {
    position: relative;
    height: 8rem;
    margin: 0 0.5rem;
    border: 1px solid #27272a;
    background: #202124;
  }
  .preview-lasso {
    position: absolute;
    left: 24%;
    top: 26%;
    width: 42%;
    height: 43%;
    border: 2px solid var(--zf-accent, #4285f4);
    border-radius: 48% 52% 44% 56%;
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 14%, transparent);
    box-shadow: 0 0 14px color-mix(in srgb, var(--zf-accent, #4285f4) 45%, transparent);
  }
  .preview-hint {
    position: absolute;
    right: 0.7rem;
    bottom: 0.6rem;
    color: #71717a;
    font-size: 0.75rem;
  }
  .preview-lens {
    position: absolute;
    left: 0.7rem;
    top: 0.6rem;
    color: var(--zf-accent, #8ab4f8);
    font-size: 0.7rem;
  }
  .preview-meta {
    justify-content: flex-start;
    flex-wrap: wrap;
    border-top: 1px solid #27272a;
  }
  footer {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding-top: 1.2rem;
    border-top: 1px solid #27272a;
  }
  button {
    background: var(--zf-accent, #4285f4);
    color: white;
    border: none;
    border-radius: 8px;
    padding: 0.5rem 1.4rem;
    font-size: 0.9rem;
    cursor: pointer;
  }
  button:hover {
    filter: brightness(0.92);
  }
  button.secondary {
    background: #27272a;
    border: 1px solid #3f3f46;
    color: #e4e4e7;
    padding: 0.38rem 0.85rem;
  }
  button.secondary.recording {
    border-color: var(--zf-accent, #4285f4);
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 24%, #27272a);
  }
  .saved {
    color: #4ade80;
    font-size: 0.9rem;
  }
  .error-note {
    color: #f87171;
    font-size: 0.8rem;
    margin: 0.25rem 0 0;
  }
  .muted {
    color: #a1a1aa;
    font-size: 0.78rem;
  }
  :global(:focus-visible) {
    outline: 2px solid var(--zf-accent, #4285f4);
    outline-offset: 2px;
  }
</style>
