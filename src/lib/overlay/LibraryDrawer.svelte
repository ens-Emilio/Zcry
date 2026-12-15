<script lang="ts">
  import {
    backend,
    type ImageExportFormat,
    type LibraryItem,
    type LibrarySettings,
    type LoadedLibraryImage,
    type SimilarCaptureMatch,
    type SyncConflictReport,
  } from "../ipc.ts";
  import { formatDate, t, tp } from "../i18n.ts";
  import { settings, showToast } from "../stores/index.svelte.ts";

  let {
    open = false,
    currentImageBase64 = null,
    onClose,
    onReopenInEditor,
    onSaveCurrent,
  }: {
    open: boolean;
    currentImageBase64?: string | null;
    onClose: () => void;
    onReopenInEditor: (loaded: LoadedLibraryImage) => void;
    onSaveCurrent?: (collectionId?: string) => void | Promise<void>;
  } = $props();

  let libSettings = $state<LibrarySettings>({
    enabled: settings.libraryEnabled,
    customDir: settings.libraryPath || null,
    maxDays: settings.libraryRetentionDays,
    maxMb: settings.libraryMaxMb,
    trashRetentionDays: 14,
  });

  let items = $state<LibraryItem[]>([]);
  let loading = $state(false);
  let searchQuery = $state("");
  let tagFilter = $state("");
  let collectionFilter = $state("");
  let favoritesOnly = $state(false);
  let includeTrash = $state(false);
  let selectedIds = $state<string[]>([]);

  let similarMatches = $state<SimilarCaptureMatch[] | null>(null);
  let thumbs = $state<Record<string, string>>({});
  let newTagInput = $state("");
  let newCollectionInput = $state("");
  let knownCollections = $state<string[]>([]);
  let customCollections = $state<string[]>([]);
  let batchDestDir = $state(settings.namedFolders[0]?.path || settings.libraryPath || "");
  let batchFormat = $state<ImageExportFormat>("png");
  let backupPath = $state("");
  let conflictReport = $state<SyncConflictReport | null>(null);
  let toolsOpen = $state(false);

  const uniqueTags = $derived.by(() => {
    const set = new Set<string>();
    for (const item of items) {
      for (const tag of item.tags) set.add(tag);
    }
    return [...set].sort();
  });

  const availableCollections = $derived.by(() => {
    const set = new Set<string>([...knownCollections, ...customCollections]);
    for (const item of items) {
      if (item.collectionId) set.add(item.collectionId);
    }
    if (collectionFilter.trim()) set.add(collectionFilter.trim());
    return [...set].sort();
  });

  $effect(() => {
    if (!open) return;
    void initDrawer();
  });

  async function initDrawer() {
    loading = true;
    try {
      const s = await backend.getLibrarySettings();
      libSettings = s;
      if (!batchDestDir && (settings.namedFolders[0]?.path || s.customDir)) {
        batchDestDir = settings.namedFolders[0]?.path || s.customDir || "";
      }
    } catch {
      // Keep local fallback settings
    }
    await runSearch();
    loading = false;
  }

  async function runSearch() {
    loading = true;
    similarMatches = null;
    try {
      const res = await backend.searchLibrary(
        searchQuery.trim() || undefined,
        tagFilter.trim() || undefined,
        collectionFilter.trim() || undefined,
        favoritesOnly,
        includeTrash
      );
      items = res;
      const merged = new Set(knownCollections);
      for (const item of res) {
        if (item.collectionId) merged.add(item.collectionId);
      }
      knownCollections = [...merged].sort();
      selectedIds = selectedIds.filter((id) => res.some((it) => it.id === id));
      void hydrateThumbnails(res.slice(0, 18));
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    } finally {
      loading = false;
    }
  }

  async function hydrateThumbnails(list: LibraryItem[]) {
    for (const item of list) {
      if (thumbs[item.id]) continue;
      try {
        const loaded = await backend.loadLibraryImage(item.id);
        thumbs = {
          ...thumbs,
          [item.id]: `data:${loaded.mimeType};base64,${loaded.imageBase64}`,
        };
      } catch {
        // Ignore individual missing thumbnails
      }
    }
  }

  async function enableLibrary() {
    try {
      const next: LibrarySettings = { ...libSettings, enabled: true };
      await backend.setLibrarySettings(next);
      libSettings = next;
      settings.libraryEnabled = true;
      await runSearch();
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  function toggleSelected(id: string) {
    if (selectedIds.includes(id)) {
      selectedIds = selectedIds.filter((x) => x !== id);
    } else {
      selectedIds = [...selectedIds, id];
    }
  }

  async function onToggleFavorite(id: string) {
    try {
      const updated = await backend.toggleFavorite(id);
      items = items.map((it) => (it.id === id ? updated : it));
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onReopen(id: string) {
    try {
      const loaded = await backend.loadLibraryImage(id);
      onReopenInEditor(loaded);
      onClose();
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onTrashOrRestore(ids: string[], restore = false) {
    if (ids.length === 0) return;
    try {
      if (restore) {
        await backend.restoreFromTrash(ids);
      } else {
        await backend.moveToTrash(ids);
      }
      selectedIds = selectedIds.filter((id) => !ids.includes(id));
      await runSearch();
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onAddTagToSelected() {
    const tag = newTagInput.trim();
    if (!tag || selectedIds.length === 0) return;
    try {
      await backend.tagLibraryItems(selectedIds, [tag], []);
      newTagInput = "";
      await runSearch();
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onRemoveTag(itemId: string, tag: string) {
    try {
      await backend.tagLibraryItems([itemId], [], [tag]);
      await runSearch();
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onMoveInCollection(index: number, delta: -1 | 1) {
    const colId = collectionFilter.trim();
    if (!colId) return;
    const nextIdx = index + delta;
    if (nextIdx < 0 || nextIdx >= items.length) return;
    const ordered = [...items];
    const [moved] = ordered.splice(index, 1);
    if (!moved) return;
    ordered.splice(nextIdx, 0, moved);
    try {
      items = await backend.reorderCollection(
        colId,
        ordered.map((it) => it.id)
      );
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onFindSimilar() {
    if (!currentImageBase64) return;
    loading = true;
    try {
      similarMatches = await backend.findSimilarCaptures(currentImageBase64, 10);
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    } finally {
      loading = false;
    }
  }

  async function onBatchExport() {
    const ids = selectedIds.length > 0 ? selectedIds : items.map((i) => i.id);
    if (ids.length === 0) return;
    const dir = batchDestDir.trim();
    if (!dir) {
      showToast(t("library.batchExport"), true);
      return;
    }
    try {
      const res = await backend.batchExportLibrary(
        ids,
        dir,
        batchFormat,
        settings.filenameTemplate
      );
      showToast(
        `${t("library.batchExport")}: ${res.exportedPaths.length} (${res.errors.length} ${t("common.error")})`
      );
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onApplyRetention() {
    try {
      const rep = await backend.applyRetentionPolicy(libSettings.maxDays, libSettings.maxMb);
      showToast(
        `${t("library.retention")}: -${rep.removedByAge + rep.removedBySize}, ${rep.remainingCount} left`
      );
      await runSearch();
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onBackup() {
    const dest = backupPath.trim();
    if (!dest) return;
    try {
      const count = await backend.backupLibrary(dest);
      showToast(`${t("library.backup")}: ${count}`);
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onRestoreBackup() {
    const src = backupPath.trim();
    if (!src) return;
    try {
      const rep = await backend.restoreLibrary(src);
      showToast(`${t("library.restore")}: +${rep.restoredCount}`);
      await runSearch();
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onCheckConflicts() {
    const dir = (libSettings.customDir || batchDestDir || ".").trim();
    try {
      conflictReport = await backend.checkSyncConflicts(dir);
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  function createCollection() {
    const name = newCollectionInput.trim();
    if (!name) return;
    if (!customCollections.includes(name)) {
      customCollections = [...customCollections, name];
    }
    collectionFilter = name;
    newCollectionInput = "";
    void runSearch();
  }

  async function onSaveCurrentWithCollection() {
    if (!onSaveCurrent) return;
    const targetCol = newCollectionInput.trim() || collectionFilter.trim() || undefined;
    if (targetCol && !customCollections.includes(targetCol)) {
      customCollections = [...customCollections, targetCol];
    }
    await onSaveCurrent(targetCol);
    newCollectionInput = "";
    await runSearch();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onClose();
    }
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="lib-backdrop"
    class:high-contrast={settings.highContrast}
    class:reduced-motion={settings.reducedMotion}
    style="--zf-ui-scale: {Math.max(0.85, Math.min(1.5, settings.uiScale || 1))};"
    onkeydown={handleKeydown}
    onpointerdown={(e) => {
      e.stopPropagation();
      if (e.target === e.currentTarget) onClose();
    }}
  >
    <div class="lib-drawer" role="dialog" aria-modal="true" tabindex="-1" aria-label={t("library.title")}>
      <header class="lib-header">
        <div>
          <h2>{t("library.title")}</h2>
          <span class="lib-count">
            {tp("library.itemCountOne", "library.itemCountMany", items.length, undefined, "library.itemCountZero")}
          </span>
        </div>
        <div class="lib-header-actions">
          {#if currentImageBase64 && onSaveCurrent}
            <button type="button" class="btn primary" onclick={() => void onSaveCurrentWithCollection()}>
              {t("cmd.saveToLibrary")}
            </button>
          {/if}
          {#if currentImageBase64}
            <button type="button" class="btn" onclick={() => void onFindSimilar()}>
              {t("search.similarLocal")}
            </button>
          {/if}
          <button
            type="button"
            class="btn"
            aria-expanded={toolsOpen}
            onclick={() => (toolsOpen = !toolsOpen)}
          >
            {t("library.retention")}
          </button>
          <button type="button" class="btn close" aria-label={t("common.close")} onclick={onClose}>
            ✕
          </button>
        </div>
      </header>

      {#if !libSettings.enabled}
        <div class="lib-banner">
          <span>{t("library.enablePrompt")}</span>
          <button type="button" class="btn primary" onclick={() => void enableLibrary()}>
            {t("common.enabled")}
          </button>
        </div>
      {/if}

      <div class="lib-filters">
        <input
          class="input flex-1"
          type="text"
          bind:value={searchQuery}
          placeholder={t("library.searchPlaceholder")}
          aria-label={t("library.searchPlaceholder")}
          onkeydown={(e) => e.key === "Enter" && void runSearch()}
        />
        <select
          class="input"
          bind:value={tagFilter}
          aria-label={t("library.tags")}
          onchange={() => void runSearch()}
        >
          <option value="">{t("library.tags")}: {t("common.none")}</option>
          {#each uniqueTags as tg (tg)}
            <option value={tg}>{tg}</option>
          {/each}
        </select>
        <select
          class="input"
          bind:value={collectionFilter}
          aria-label={t("library.collections")}
          onchange={() => void runSearch()}
        >
          <option value="">{t("library.collections")}: {t("common.none")}</option>
          {#each availableCollections as col (col)}
            <option value={col}>{col}</option>
          {/each}
        </select>
        <div class="collection-create">
          <input
            class="input"
            type="text"
            bind:value={newCollectionInput}
            placeholder={t("library.collections")}
            aria-label={t("library.collections")}
            onkeydown={(e) => e.key === "Enter" && createCollection()}
          />
          <button
            type="button"
            class="btn"
            disabled={!newCollectionInput.trim()}
            onclick={createCollection}
            aria-label={`${t("common.apply")} ${t("library.collections")}`}
          >
            +
          </button>
        </div>
        <button
          type="button"
          class="btn"
          class:active={favoritesOnly}
          onclick={() => {
            favoritesOnly = !favoritesOnly;
            void runSearch();
          }}
        >
          ★ {t("library.favorites")}
        </button>
        <button
          type="button"
          class="btn"
          class:active={includeTrash}
          onclick={() => {
            includeTrash = !includeTrash;
            void runSearch();
          }}
        >
          {t("library.trash")}
        </button>
        <button type="button" class="btn" onclick={() => void runSearch()}>
          {t("common.search")}
        </button>
      </div>

      {#if toolsOpen}
        <div class="lib-tools">
          <div class="tool-row">
            <button type="button" class="btn" onclick={() => void onApplyRetention()}>
              {t("library.retention")} ({libSettings.maxDays}d / {libSettings.maxMb}MB)
            </button>
            <button type="button" class="btn" onclick={() => void onCheckConflicts()}>
              {t("library.syncConflicts")}
            </button>
          </div>
          <div class="tool-row">
            <input
              class="input flex-1"
              type="text"
              bind:value={backupPath}
              placeholder="/path/to/library-backup.zip"
              aria-label={t("library.backup")}
            />
            <button type="button" class="btn" onclick={() => void onBackup()}>
              {t("library.backup")}
            </button>
            <button type="button" class="btn" onclick={() => void onRestoreBackup()}>
              {t("library.restore")}
            </button>
          </div>
          {#if conflictReport}
            <div class="conflict-note">
              {conflictReport.hasConflicts
                ? `${conflictReport.conflictFiles.length} conflicts, ${conflictReport.missingImages.length} missing`
                : `OK (${conflictReport.libraryDir})`}
            </div>
          {/if}
        </div>
      {/if}

      {#if similarMatches}
        <div class="similar-bar">
          <div class="similar-head">
            <strong>{t("search.similarLocal")} ({similarMatches.length})</strong>
            <button type="button" class="btn" onclick={() => (similarMatches = null)}>
              {t("common.close")}
            </button>
          </div>
          <div class="similar-list">
            {#each similarMatches as match (match.item.id)}
              <button type="button" class="sim-card" onclick={() => void onReopen(match.item.id)}>
                <span>d={match.distance}</span>
                <span>{match.item.ocrText.slice(0, 40) || match.item.id}</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <div class="lib-grid">
        {#if loading}
          <div class="lib-empty">{t("common.loading")}</div>
        {:else if items.length === 0}
          <div class="lib-empty">
            {tp("library.itemCountOne", "library.itemCountMany", 0, undefined, "library.itemCountZero")}
          </div>
        {:else}
          {#each items as item, idx (item.id)}
            <div class="lib-card" class:selected={selectedIds.includes(item.id)}>
              <div class="card-top">
                <label class="card-check">
                  <input
                    type="checkbox"
                    checked={selectedIds.includes(item.id)}
                    onchange={() => toggleSelected(item.id)}
                  />
                  <span>{formatDate(item.createdAt < 1e12 ? item.createdAt * 1000 : item.createdAt)}</span>
                </label>
                <div class="card-top-actions">
                  {#if collectionFilter}
                    <button
                      type="button"
                      class="icon-btn"
                      disabled={idx === 0}
                      onclick={() => void onMoveInCollection(idx, -1)}
                      title="Move up"
                    >
                      ↑
                    </button>
                    <button
                      type="button"
                      class="icon-btn"
                      disabled={idx === items.length - 1}
                      onclick={() => void onMoveInCollection(idx, 1)}
                      title="Move down"
                    >
                      ↓
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="icon-btn"
                    class:fav={item.favorite}
                    aria-label={t("library.favorites")}
                    onclick={() => void onToggleFavorite(item.id)}
                  >
                    {item.favorite ? "★" : "☆"}
                  </button>
                </div>
              </div>

              {#if thumbs[item.id]}
                <img class="card-thumb" src={thumbs[item.id]} alt={item.ocrText.slice(0, 40)} />
              {/if}

              <p class="card-ocr">{item.ocrText || item.id}</p>

              {#if item.collectionId || item.tags.length > 0}
                <div class="card-tags">
                  {#if item.collectionId}
                    <button
                      type="button"
                      class="tag-pill collection-pill"
                      onclick={() => {
                        collectionFilter = item.collectionId ?? "";
                        void runSearch();
                      }}
                    >
                      📁 {item.collectionId}
                    </button>
                  {/if}
                  {#each item.tags as tg (tg)}
                    <span class="tag-pill">
                      {tg}
                      <button
                        type="button"
                        class="tag-x"
                        aria-label={`${t("common.delete")} ${tg}`}
                        onclick={() => void onRemoveTag(item.id, tg)}
                      >
                        ×
                      </button>
                    </span>
                  {/each}
                </div>
              {/if}

              <div class="card-actions">
                <button type="button" class="btn primary" onclick={() => void onReopen(item.id)}>
                  {t("library.reopenInEditor")}
                </button>
                {#if item.trashedAt}
                  <button
                    type="button"
                    class="btn"
                    onclick={() => void onTrashOrRestore([item.id], true)}
                  >
                    {t("common.restore")}
                  </button>
                {:else}
                  <button
                    type="button"
                    class="btn"
                    onclick={() => void onTrashOrRestore([item.id], false)}
                  >
                    {t("common.delete")}
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        {/if}
      </div>

      <footer class="lib-footer">
        <div class="footer-group">
          <input
            class="input"
            type="text"
            bind:value={newTagInput}
            placeholder={t("library.tags")}
            aria-label={t("library.tags")}
          />
          <button
            type="button"
            class="btn"
            disabled={selectedIds.length === 0 || !newTagInput.trim()}
            onclick={() => void onAddTagToSelected()}
          >
            + {t("library.tags")} ({selectedIds.length})
          </button>
          {#if selectedIds.length > 0}
            <button
              type="button"
              class="btn"
              onclick={() => void onTrashOrRestore(selectedIds, includeTrash)}
            >
              {includeTrash ? t("common.restore") : t("common.delete")} ({selectedIds.length})
            </button>
          {/if}
        </div>
        <div class="footer-group">
          <input
            class="input"
            type="text"
            bind:value={batchDestDir}
            placeholder={t("library.namedFolders")}
            aria-label={t("library.batchExport")}
          />
          <select class="input" bind:value={batchFormat} aria-label={t("edit.format")}>
            <option value="png">PNG</option>
            <option value="jpeg">JPEG</option>
            <option value="webp">WebP</option>
          </select>
          <button type="button" class="btn primary" onclick={() => void onBatchExport()}>
            {t("library.batchExport")}
          </button>
        </div>
      </footer>
    </div>
  </div>
{/if}

<style>
  .lib-backdrop {
    position: fixed;
    inset: 0;
    z-index: 110;
    background: rgba(8, 10, 14, 0.68);
    display: flex;
    justify-content: flex-end;
    font-size: calc(13px * var(--zf-ui-scale, 1));
    cursor: default;
  }
  .lib-drawer {
    width: min(760px, 95vw);
    height: 100%;
    background: rgba(22, 24, 30, 0.98);
    color: #f2f4f8;
    border-left: 1px solid rgba(255, 255, 255, 0.16);
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    box-sizing: border-box;
  }
  .high-contrast .lib-drawer {
    background: #000000;
    color: #ffffff;
    border-left: 2px solid #ffffff;
  }
  .lib-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }
  .lib-header h2 {
    margin: 0;
    font-size: 1.2em;
  }
  .lib-count {
    font-size: 0.85em;
    opacity: 0.7;
  }
  .lib-header-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .lib-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.08);
  }
  .lib-filters {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }
  .collection-create {
    display: inline-flex;
    gap: 4px;
    align-items: center;
  }
  .collection-create .input {
    width: 120px;
  }
  .collection-pill {
    border: 1px solid color-mix(in srgb, var(--zf-accent, #4285f4) 45%, transparent);
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 18%, transparent);
    color: inherit;
    cursor: pointer;
  }
  .lib-tools {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.1);
  }
  .tool-row {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .conflict-note {
    font-size: 0.88em;
    opacity: 0.85;
  }
  .similar-bar {
    padding: 8px 10px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--zf-accent, #4285f4) 45%, transparent);
  }
  .similar-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 6px;
  }
  .similar-list {
    display: flex;
    gap: 6px;
    overflow-x: auto;
  }
  .sim-card {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px 8px;
    border-radius: 6px;
    border: 1px solid rgba(255, 255, 255, 0.2);
    background: rgba(0, 0, 0, 0.35);
    color: inherit;
    cursor: pointer;
    font-size: 0.85em;
  }
  .lib-grid {
    flex: 1;
    overflow-y: auto;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 10px;
    align-content: start;
  }
  .lib-empty {
    grid-column: 1 / -1;
    padding: 36px;
    text-align: center;
    opacity: 0.65;
  }
  .lib-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.12);
  }
  .lib-card.selected {
    border-color: var(--zf-accent, #4285f4);
  }
  .card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 0.8em;
    opacity: 0.85;
  }
  .card-check {
    display: flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
  }
  .card-top-actions {
    display: flex;
    gap: 4px;
  }
  .card-thumb {
    width: 100%;
    height: 110px;
    object-fit: cover;
    border-radius: 6px;
    background: rgba(0, 0, 0, 0.35);
  }
  .card-ocr {
    margin: 0;
    font-size: 0.86em;
    line-height: 1.35;
    display: -webkit-box;
    line-clamp: 3;
    -webkit-line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    flex: 1;
  }
  .card-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .tag-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 0.78em;
    padding: 2px 6px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.12);
  }
  .tag-x {
    border: 0;
    background: transparent;
    color: inherit;
    cursor: pointer;
    padding: 0;
    font-size: 1em;
  }
  .card-actions {
    display: flex;
    gap: 6px;
  }
  .lib-footer {
    border-top: 1px solid rgba(255, 255, 255, 0.14);
    padding-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .footer-group {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }
  .input {
    padding: 6px 9px;
    border-radius: 7px;
    border: 1px solid rgba(255, 255, 255, 0.2);
    background: rgba(0, 0, 0, 0.35);
    color: inherit;
    font-size: 0.92em;
  }
  .flex-1 {
    flex: 1;
    min-width: 140px;
  }
  .btn {
    padding: 6px 10px;
    border-radius: 7px;
    border: 1px solid rgba(255, 255, 255, 0.2);
    background: rgba(255, 255, 255, 0.08);
    color: inherit;
    font-size: 0.9em;
    cursor: pointer;
    white-space: nowrap;
  }
  .btn.primary {
    background: var(--zf-accent, #4285f4);
    border-color: var(--zf-accent, #4285f4);
    color: #ffffff;
  }
  .btn.active {
    border-color: var(--zf-accent, #4285f4);
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 22%, transparent);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .icon-btn {
    border: 1px solid rgba(255, 255, 255, 0.2);
    background: transparent;
    color: inherit;
    border-radius: 5px;
    padding: 1px 6px;
    cursor: pointer;
  }
  .icon-btn.fav {
    color: #fbbf24;
  }
  .reduced-motion * {
    transition: none !important;
    animation: none !important;
  }
</style>
