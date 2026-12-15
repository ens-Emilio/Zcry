<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import {
    backend,
    type AudioSource,
    type MusicHistoryEntry,
  } from "../lib/ipc.ts";
  import { formatDate, getLocale, t } from "../lib/i18n.ts";
  import {
    accentCssValue,
    musicState,
    settings,
    showToast,
    toast,
  } from "../lib/stores/index.svelte.ts";

  type MusicResult = {
    status: string;
    track?: { title?: string; artist?: string; album?: string; cover_art_url?: string; share_url?: string };
    recognition?: { title?: string; artist?: string; album?: string; cover_art_url?: string; share_url?: string };
    error?: string;
  };

  let busy = $state(false);
  let stopping = $state(false);
  let result = $state<MusicResult | null>(null);
  let history = $state<MusicHistoryEntry[]>([]);

  let audioSources = $state<AudioSource[]>([]);
  let loadingSources = $state(false);
  let audioSourcesError = $state<string | null>(null);
  let selectedAudioSource = $derived(settings.preferredAudioSource ?? "");

  let audioFilePath = $state("");
  let recognizingFile = $state(false);

  let editingTagsFor = $state<number | null>(null);
  let tagDrafts = $state<Record<number, string>>({});
  let exporting = $state<"csv" | "m3u" | null>(null);

  let accentCss = $derived(accentCssValue(settings.useSystemAccent));
  let isPt = $derived(getLocale() === "pt-BR");

  function msg(enText: string, ptText: string): string {
    return isPt ? ptText : enText;
  }

  function formatTrackTimestamp(ts: number): string {
    if (!Number.isFinite(ts) || ts <= 0) return "";
    const ms = ts < 1e12 ? ts * 1000 : ts;
    return formatDate(ms);
  }

  function encodeUtf8Base64(content: string): string {
    return btoa(unescape(encodeURIComponent(content)));
  }

  async function loadAudioSources() {
    loadingSources = true;
    audioSourcesError = null;
    try {
      audioSources = await backend.listAudioSources();
    } catch (err) {
      audioSourcesError = String(err);
    } finally {
      loadingSources = false;
    }
  }

  async function onAudioSourceChange(value: string) {
    settings.preferredAudioSource = value.trim() || null;
    try {
      await backend.setSettings({ ...settings });
      showToast(t("settings.saved"));
    } catch (err) {
      showToast(String(err), true);
    }
  }

  async function refreshHistory() {
    try {
      const items = await backend.getMusicHistory();
      history = items;
      musicState.history = items;
    } catch {
      // Ignore transient read errors while initializing.
    }
  }

  onMount(() => {
    let unlisten: (() => void) | null = null;
    void (async () => {
      await Promise.all([refreshHistory(), loadAudioSources()]);
      unlisten = await listen<MusicResult>("zeroflow://music-result", (event) => {
        result = event.payload;
        musicState.lastResult = event.payload;
        busy = false;
        stopping = false;
        if (event.payload.status === "matched") {
          const title = event.payload.recognition?.title ?? event.payload.track?.title ?? "?";
          const artist = event.payload.recognition?.artist ?? event.payload.track?.artist ?? "?";
          showToast(`${title} - ${artist}`);
          void refreshHistory();
        } else if (event.payload.status === "no_match") {
          showToast(msg("No match; try with louder audio", "Sem correspondencia; tente com audio mais alto"), true);
        } else if (event.payload.status === "rate_limited") {
          showToast(msg("Shazam rate-limited, try again later", "Limite do Shazam atingido, tente mais tarde"), true);
        } else if (event.payload.status === "cancelled") {
          showToast(msg("Music listening stopped", "Escuta de musica interrompida"));
        } else if (event.payload.status === "service_error") {
          showToast(`${t("common.error")}: ${event.payload.error ?? ""}`, true);
        }
      });
    })();
    return () => {
      try {
        unlisten?.();
      } catch {}
    };
  });

  async function clearHistory() {
    const prompt = msg(
      "Clear all saved music history? This cannot be undone.",
      "Limpar todo o historico musical salvo? Isso nao pode ser desfeito."
    );
    if (!window.confirm(prompt)) return;
    try {
      await backend.clearMusicHistory();
      history = [];
      musicState.history = [];
      showToast(t("music.historyCleared"));
    } catch (e) {
      showToast(String(e), true);
    }
  }

  async function recognize() {
    if (busy || recognizingFile) return;
    busy = true;
    result = null;
    try {
      await backend.startMusicRecognition();
      showToast(msg("Listening... keep music playing (12s)", "Ouvindo... mantenha a musica tocando (12s)"));
    } catch (e) {
      result = { status: "service_error", error: String(e) };
      showToast(String(e), true);
      busy = false;
    }
  }

  async function stop() {
    if (!busy || stopping) return;
    stopping = true;
    try {
      await backend.stopMusicRecognition();
    } catch (e) {
      stopping = false;
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function recognizeFromFile(e?: Event) {
    e?.preventDefault();
    const trimmed = audioFilePath.trim();
    if (!trimmed || busy || recognizingFile) return;
    recognizingFile = true;
    result = null;
    try {
      const res = (await backend.recognizeMusicFile(trimmed)) as MusicResult;
      result = res;
      musicState.lastResult = res;
      if (res.status === "matched") {
        const title = res.recognition?.title ?? res.track?.title ?? "?";
        const artist = res.recognition?.artist ?? res.track?.artist ?? "?";
        showToast(`${title} - ${artist}`);
        await refreshHistory();
      } else if (res.status === "no_match") {
        showToast(msg("No match found in audio file", "Nenhuma correspondencia encontrada no arquivo"), true);
      } else if (res.status === "service_error") {
        showToast(`${t("common.error")}: ${res.error ?? ""}`, true);
      }
    } catch (err) {
      result = { status: "service_error", error: String(err) };
      showToast(String(err), true);
    } finally {
      recognizingFile = false;
    }
  }

  async function toggleFavorite(timestamp: number) {
    try {
      const updated = await backend.toggleMusicFavorite(timestamp);
      history = updated;
      musicState.history = updated;
    } catch (err) {
      showToast(String(err), true);
    }
  }

  function openTagEditor(entry: MusicHistoryEntry) {
    if (editingTagsFor === entry.timestamp) {
      editingTagsFor = null;
      return;
    }
    editingTagsFor = entry.timestamp;
    tagDrafts[entry.timestamp] = entry.tags.join(", ");
  }

  async function saveTags(timestamp: number) {
    const raw = tagDrafts[timestamp] ?? "";
    const parsed = raw
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    try {
      const updated = await backend.setMusicTags(timestamp, parsed);
      history = updated;
      musicState.history = updated;
      editingTagsFor = null;
      showToast(t("settings.saved"));
    } catch (err) {
      showToast(String(err), true);
    }
  }

  async function removeTag(entry: MusicHistoryEntry, tagToRemove: string) {
    const nextTags = entry.tags.filter((tag) => tag !== tagToRemove);
    try {
      const updated = await backend.setMusicTags(entry.timestamp, nextTags);
      history = updated;
      musicState.history = updated;
      if (editingTagsFor === entry.timestamp) {
        tagDrafts[entry.timestamp] = nextTags.join(", ");
      }
    } catch (err) {
      showToast(String(err), true);
    }
  }

  async function exportHistory(format: "csv" | "m3u") {
    if (exporting) return;
    exporting = format;
    try {
      const payload = await backend.exportMusicHistory(format);
      const filename = `zeroflow-music.${format}`;
      const filterName = format === "csv" ? "CSV file" : "M3U playlist";
      const outPath = await backend.saveExportFile(
        encodeUtf8Base64(payload),
        filename,
        filterName,
        [format]
      );
      if (!outPath) return;
      if (typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
        void navigator.clipboard.writeText(payload).catch(() => {});
      }
      const label =
        format === "csv"
          ? msg("Exported CSV history", "Historico CSV exportado")
          : msg("Exported M3U playlist", "Playlist M3U exportada");
      showToast(`${label}: ${outPath}`);
    } catch (err) {
      showToast(String(err), true);
    } finally {
      exporting = null;
    }
  }
</script>

<main class="music" aria-label={t("music.identify")} style="--zf-accent: {accentCss};">
  <h1>{t("app.name")} - {t("music.identify")}</h1>
  <p class="hint">
    {msg(
      "Plays from speakers/monitor. Captures what is currently audible.",
      "Captura o audio reproduzido pelos alto-falantes ou monitor."
    )}
  </p>

  <section class="controls-panel" aria-label={t("music.audioSource")}>
    <div class="source-row">
      <label class="field-label" for="music-audio-source">{t("music.audioSource")}</label>
      <div class="source-controls">
        <select
          id="music-audio-source"
          value={selectedAudioSource}
          disabled={loadingSources}
          onchange={(e) => void onAudioSourceChange(e.currentTarget.value)}
        >
          <option value="">{msg("Default monitor source", "Fonte de monitoramento padrao")}</option>
          {#each audioSources as source (source.id)}
            <option value={source.name}>
              {source.description || source.name}{source.isMonitor ? " (Monitor)" : ""}
            </option>
          {/each}
        </select>
        <button
          type="button"
          class="secondary small"
          onclick={() => void loadAudioSources()}
          disabled={loadingSources}
        >
          {loadingSources ? t("common.loading") : t("common.retry")}
        </button>
      </div>
      {#if audioSourcesError}
        <p class="muted error">{audioSourcesError}</p>
      {/if}
    </div>

    <div class="actions">
      <button type="button" onclick={recognize} disabled={busy || recognizingFile} aria-busy={busy}>
        {busy ? msg("Listening...", "Ouvindo...") : t("music.identify")}
      </button>
      {#if busy}
        <button type="button" class="secondary" onclick={stop} disabled={stopping}>
          {stopping ? msg("Stopping...", "Parando...") : msg("Stop", "Parar")}
        </button>
      {/if}
    </div>

    <form class="file-row" onsubmit={(e) => void recognizeFromFile(e)}>
      <label class="field-label" for="music-file-path">{t("music.fromFile")}</label>
      <div class="file-controls">
        <input
          id="music-file-path"
          type="text"
          bind:value={audioFilePath}
          placeholder="/path/to/audio.wav"
          aria-label={t("music.fromFile")}
        />
        <button
          type="submit"
          class="secondary"
          disabled={busy || recognizingFile || !audioFilePath.trim()}
          aria-busy={recognizingFile}
        >
          {recognizingFile ? t("common.loading") : t("music.fromFile")}
        </button>
      </div>
    </form>
  </section>

  {#if result}
    <section class="result" aria-live="polite">
      {#if result.status === "matched"}
        {@const cover = result.recognition?.cover_art_url ?? result.track?.cover_art_url}
        {@const title = result.recognition?.title ?? result.track?.title}
        {@const artist = result.recognition?.artist ?? result.track?.artist}
        {@const album = result.recognition?.album ?? result.track?.album}
        {@const shareUrl = result.recognition?.share_url ?? result.track?.share_url}
        <div class="card">
          {#if cover}<img src={cover} alt="" width="96" height="96" />{/if}
          <div>
            <div class="title">{title}</div>
            <div class="artist">{artist}</div>
            {#if album}<div class="album">{album}</div>{/if}
            {#if shareUrl}
              <a href={shareUrl} target="_blank" rel="noreferrer">
                {msg("Open in Shazam", "Abrir no Shazam")}
              </a>
            {/if}
          </div>
        </div>
      {:else if result.status === "no_match"}
        <p class="muted">
          {msg(
            "No match. Make sure music is playing audibly and try again.",
            "Sem correspondencia. Verifique se a musica esta audivel e tente novamente."
          )}
        </p>
      {:else if result.status === "rate_limited"}
        <p class="muted">
          {msg(
            "Rate-limited by Shazam. Wait a minute and retry.",
            "Limite de requisicoes do Shazam atingido. Aguarde um minuto e tente novamente."
          )}
        </p>
      {:else}
        <p class="muted error">{t("common.error")}: {result.error ?? msg("unknown", "desconhecido")}</p>
      {/if}
    </section>
  {/if}

  {#if history.length}
    <section class="history" aria-label={msg("Listening history", "Historico de escuta")}>
      <div class="history-header">
        <h2>{msg("History", "Historico")}</h2>
        <div class="history-actions">
          <button
            type="button"
            class="secondary small"
            onclick={() => void exportHistory("csv")}
            disabled={exporting !== null}
          >
            {t("music.exportCsv")}
          </button>
          <button
            type="button"
            class="secondary small"
            onclick={() => void exportHistory("m3u")}
            disabled={exporting !== null}
          >
            {t("music.exportM3u")}
          </button>
          <button
            type="button"
            class="secondary small"
            onclick={clearHistory}
            aria-label={t("common.clear")}
          >
            {t("common.clear")}
          </button>
        </div>
      </div>

      <div class="history-list">
        {#each history as h (h.timestamp)}
          <article class="card small">
            {#if h.cover_url}<img src={h.cover_url} alt="" width="52" height="52" />{/if}
            <div class="entry-body">
              <div class="entry-top">
                <div class="entry-meta">
                  <div class="title">{h.title} - {h.artist}</div>
                  {#if h.album}<div class="album">{h.album}</div>{/if}
                  <div class="timestamp">{formatTrackTimestamp(h.timestamp)}</div>
                </div>
                <div class="entry-buttons">
                  <button
                    type="button"
                    class="icon-btn"
                    class:favorite-active={h.favorite}
                    aria-pressed={h.favorite}
                    aria-label={t("music.favorite")}
                    title={t("music.favorite")}
                    onclick={() => void toggleFavorite(h.timestamp)}
                  >
                    {h.favorite ? "★" : "☆"}
                  </button>
                  <button
                    type="button"
                    class="secondary small"
                    onclick={() => openTagEditor(h)}
                    aria-expanded={editingTagsFor === h.timestamp}
                  >
                    {t("music.tags")}
                  </button>
                </div>
              </div>

              {#if h.tags.length > 0}
                <div class="tag-list" aria-label={t("music.tags")}>
                  {#each h.tags as tag}
                    <span class="tag-chip">
                      <span>{tag}</span>
                      <button
                        type="button"
                        class="tag-remove"
                        aria-label={`${t("common.delete")} ${tag}`}
                        onclick={() => void removeTag(h, tag)}
                      >
                        ×
                      </button>
                    </span>
                  {/each}
                </div>
              {/if}

              {#if editingTagsFor === h.timestamp}
                <form
                  class="tag-editor"
                  onsubmit={(e) => {
                    e.preventDefault();
                    void saveTags(h.timestamp);
                  }}
                >
                  <input
                    type="text"
                    bind:value={tagDrafts[h.timestamp]}
                    placeholder={msg("pop, chill, workout", "pop, relax, treino")}
                    aria-label={t("music.tags")}
                  />
                  <button type="submit" class="small">{t("common.save")}</button>
                  <button
                    type="button"
                    class="secondary small"
                    onclick={() => (editingTagsFor = null)}
                  >
                    {t("common.cancel")}
                  </button>
                </form>
              {/if}

              {#if h.shazam_url}
                <a href={h.shazam_url} target="_blank" rel="noreferrer">Shazam</a>
              {/if}
            </div>
          </article>
        {/each}
      </div>
    </section>
  {/if}

  {#if toast.visible}
    <div class="toast" class:toast-error={toast.isError} role="status" aria-live="polite">
      {toast.message}
    </div>
  {/if}
</main>

<style>
  .music {
    padding: 1.25rem 1.5rem;
    max-width: 640px;
    font-family: system-ui, sans-serif;
    color: var(--zf-text, #e0e0e0);
    background: var(--zf-bg, #1a1a1a);
    min-height: 100vh;
    box-sizing: border-box;
  }
  h1 {
    font-size: 1.15rem;
    font-weight: 700;
    margin: 0 0 0.25rem;
  }
  h2 {
    font-size: 1rem;
    margin: 0;
  }
  .hint {
    font-size: 0.85rem;
    color: var(--zf-muted, #a1a1aa);
    margin: 0 0 1rem;
  }
  .controls-panel {
    display: flex;
    flex-direction: column;
    gap: 0.85rem;
    margin-bottom: 1rem;
    padding: 0.9rem;
    border-radius: 12px;
    background: var(--zf-surface-elevated, #222);
    border: 1px solid var(--zf-border, #333);
  }
  .field-label {
    display: block;
    font-size: 0.8rem;
    color: var(--zf-muted, #a1a1aa);
    margin-bottom: 0.3rem;
  }
  .source-controls,
  .file-controls {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
  select,
  input[type="text"] {
    flex: 1;
    min-width: 0;
    background: var(--zf-surface, #27272a);
    border: 1px solid var(--zf-border, #3f3f46);
    color: var(--zf-text, #e4e4e7);
    border-radius: 8px;
    padding: 0.42rem 0.65rem;
    font-size: 0.88rem;
  }
  .actions {
    display: flex;
    gap: 0.6rem;
    flex-wrap: wrap;
  }
  button {
    padding: 0.5rem 1rem;
    border-radius: 999px;
    border: 1px solid transparent;
    background: var(--zf-accent);
    color: #fff;
    font-weight: 600;
    cursor: pointer;
    font-size: 0.88rem;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button.secondary {
    background: var(--zf-surface, #3a3a3a);
    color: var(--zf-text, #e4e4e7);
    border-color: var(--zf-border, #444);
  }
  button.small {
    padding: 0.35rem 0.75rem;
    font-size: 0.8rem;
  }
  button.icon-btn {
    background: transparent;
    border: 1px solid var(--zf-border, #3f3f46);
    color: var(--zf-muted, #a1a1aa);
    padding: 0.25rem 0.55rem;
    font-size: 1rem;
    line-height: 1;
  }
  button.icon-btn.favorite-active {
    color: #facc15;
    border-color: #facc15;
  }
  .result {
    margin-bottom: 1rem;
  }
  .history-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin: 1rem 0 0.65rem;
  }
  .history-actions {
    display: flex;
    gap: 0.45rem;
    flex-wrap: wrap;
  }
  .history-list {
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  .card {
    display: flex;
    gap: 0.9rem;
    align-items: flex-start;
    background: var(--zf-surface-elevated, #222);
    border: 1px solid var(--zf-border, #333);
    border-radius: 12px;
    padding: 0.9rem;
  }
  .card img {
    border-radius: 8px;
    flex-shrink: 0;
  }
  .entry-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .entry-top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 0.6rem;
  }
  .entry-meta {
    min-width: 0;
  }
  .entry-buttons {
    display: flex;
    gap: 0.4rem;
    align-items: center;
    flex-shrink: 0;
  }
  .title {
    font-weight: 700;
  }
  .artist {
    opacity: 0.85;
  }
  .album,
  .timestamp {
    color: var(--zf-muted, #a1a1aa);
    font-size: 0.82rem;
  }
  .tag-list {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  .tag-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.15rem 0.5rem;
    border-radius: 999px;
    background: color-mix(in srgb, var(--zf-accent) 20%, transparent);
    border: 1px solid color-mix(in srgb, var(--zf-accent) 50%, transparent);
    font-size: 0.78rem;
  }
  .tag-remove {
    background: transparent;
    border: 0;
    color: inherit;
    padding: 0;
    font-size: 0.9rem;
    line-height: 1;
  }
  .tag-editor {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }
  .muted {
    color: var(--zf-muted, #a1a1aa);
    margin: 0.25rem 0 0;
  }
  .muted.error {
    color: #f28b82;
  }
  a {
    color: var(--zf-accent);
    font-size: 0.85rem;
    width: fit-content;
  }
  .toast {
    position: fixed;
    right: 1rem;
    bottom: 1rem;
    padding: 0.55rem 0.9rem;
    border-radius: 10px;
    background: var(--zf-surface, #27272a);
    border: 1px solid var(--zf-accent);
    color: var(--zf-text, #fff);
    font-size: 0.85rem;
    z-index: 40;
  }
  .toast.toast-error {
    border-color: #f28b82;
    color: #fecaca;
  }
  :global(:focus-visible) {
    outline: 2px solid var(--zf-focus, var(--zf-accent));
    outline-offset: 2px;
  }
</style>
