<script lang="ts">
  import { onMount, tick } from "svelte";
  import { t } from "../lib/i18n.ts";
  import {
    accentCssValue,
    announceA11y,
    settings,
    showToast,
    type OcrWord,
  } from "../lib/stores/index.svelte.ts";

  interface Props {
    words: OcrWord[];
    imageDataUrl: string;
    onClose: () => void;
    onSearch: (word: string) => void;
    onWordsChange?: (words: OcrWord[]) => void;
  }

  let { words, imageDataUrl, onClose, onSearch, onWordsChange }: Props = $props();

  let localWords = $state<OcrWord[]>([]);
  $effect(() => {
    localWords = words.map((w) => ({ ...w }));
  });

  let hoveredIdx = $state<number | null>(null);
  let editMode = $state(false);
  let editingIdx = $state<number | null>(null);
  let editingText = $state("");
  let editInputRef: HTMLInputElement | undefined = $state();
  let imgRef: HTMLImageElement | undefined = $state();
  let frame = $state({ naturalW: 0, naturalH: 0, renderW: 0, renderH: 0 });
  let accentCss = $derived(accentCssValue(settings.useSystemAccent));

  const lowConfidenceCount = $derived(
    localWords.filter((w) => typeof w.confidence === "number" && w.confidence < 70).length
  );

  function isLowConfidence(w: OcrWord): boolean {
    return typeof w.confidence === "number" && w.confidence < 70;
  }

  function measureFrame() {
    if (!imgRef) return;
    frame = {
      naturalW: imgRef.naturalWidth,
      naturalH: imgRef.naturalHeight,
      renderW: imgRef.clientWidth,
      renderH: imgRef.clientHeight,
    };
  }

  let positionedWords = $derived.by(() => {
    const { naturalW, naturalH, renderW, renderH } = frame;
    if (naturalW <= 0 || naturalH <= 0 || renderW <= 0 || renderH <= 0) {
      return [] as { word: OcrWord; index: number; style: string; lowConfidence: boolean }[];
    }
    const scaleX = renderW / naturalW;
    const scaleY = renderH / naturalH;
    const result: { word: OcrWord; index: number; style: string; lowConfidence: boolean }[] = [];
    for (let i = 0; i < localWords.length; i++) {
      const w = localWords[i]!;
      const x1 = Math.max(0, Math.min(naturalW, w.x));
      const y1 = Math.max(0, Math.min(naturalH, w.y));
      const x2 = Math.max(0, Math.min(naturalW, w.x + w.width));
      const y2 = Math.max(0, Math.min(naturalH, w.y + w.height));
      if (x2 <= x1 || y2 <= y1) continue;
      result.push({
        word: w,
        index: i,
        lowConfidence: isLowConfidence(w),
        style: `left: ${x1 * scaleX}px; top: ${y1 * scaleY}px; width: ${(x2 - x1) * scaleX}px; height: ${(y2 - y1) * scaleY}px;`,
      });
    }
    return result;
  });

  onMount(() => {
    measureFrame();
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(() => measureFrame()) : null;
    if (ro && imgRef) ro.observe(imgRef);
    window.addEventListener("resize", measureFrame);
    return () => {
      ro?.disconnect();
      window.removeEventListener("resize", measureFrame);
    };
  });

  async function startEditing(idx: number) {
    const w = localWords[idx];
    if (!w) return;
    editingIdx = idx;
    editingText = w.text;
    await tick();
    editInputRef?.focus();
    editInputRef?.select();
  }

  function commitEdit(idx: number) {
    if (editingIdx !== idx) return;
    const nextText = editingText.trim();
    const current = localWords[idx];
    editingIdx = null;
    if (!current || !nextText || nextText === current.text) return;
    const next = localWords.map((w, i) =>
      i === idx ? { ...w, text: nextText, confidence: 100 } : w
    );
    localWords = next;
    onWordsChange?.(next);
    announceA11y(nextText);
  }

  function cancelEdit() {
    editingIdx = null;
    editingText = "";
  }

  function handleClick(idx: number) {
    const w = localWords[idx];
    if (!w) return;
    if (editMode || isLowConfidence(w)) {
      void startEditing(idx);
      return;
    }
    onSearch(w.text);
    onClose();
  }

  function copyAllWords() {
    const text = localWords.map((w) => w.text).join(" ").trim();
    if (!text) return;
    void navigator.clipboard.writeText(text).catch(() => {});
    showToast(`${t("common.copied")}: ${text.slice(0, 60)}`);
  }
</script>

<div
  class="text-panel"
  class:high-contrast={settings.highContrast}
  class:reduced-motion={settings.reducedMotion}
  style="--zf-accent: {accentCss}; --zf-ui-scale: {Math.max(0.85, Math.min(1.5, settings.uiScale || 1))};"
>
  <div class="image-frame">
    <img
      bind:this={imgRef}
      class="text-preview"
      src={imageDataUrl}
      alt="OCR crop"
      onload={measureFrame}
    />
    <div class="words-layer">
      {#each positionedWords as item (item.index)}
        {#if editingIdx === item.index}
          <input
            bind:this={editInputRef}
            class="word-edit-input"
            style={item.style}
            type="text"
            bind:value={editingText}
            aria-label={t("common.edit")}
            onblur={() => commitEdit(item.index)}
            onkeydown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                e.stopPropagation();
                commitEdit(item.index);
              } else if (e.key === "Escape") {
                e.preventDefault();
                e.stopPropagation();
                cancelEdit();
              }
            }}
          />
        {:else}
          <div
            class="word-wrap"
            role="group"
            style={item.style}
            onmouseenter={() => (hoveredIdx = item.index)}
            onmouseleave={() => (hoveredIdx = null)}
          >
            <button
              type="button"
              class="word-box"
              class:hover={hoveredIdx === item.index}
              class:low-confidence={item.lowConfidence}
              onclick={() => handleClick(item.index)}
              ondblclick={(e) => {
                e.preventDefault();
                void startEditing(item.index);
              }}
              title={item.lowConfidence
                ? `${t("ocr.lowConfidence")} (${Math.round(item.word.confidence ?? 0)}%): ${item.word.text}`
                : item.word.text}
              aria-label={item.lowConfidence
                ? `${t("ocr.lowConfidence")}: ${item.word.text}`
                : `${t("common.search")}: ${item.word.text}`}
            >
              <span class="word-text">{item.word.text}</span>
            </button>
            {#if hoveredIdx === item.index || item.lowConfidence}
              <button
                type="button"
                class="word-edit-trigger"
                title={t("common.edit")}
                aria-label={`${t("common.edit")} ${item.word.text}`}
                onclick={(e) => {
                  e.stopPropagation();
                  void startEditing(item.index);
                }}
              >
                ✎
              </button>
            {/if}
          </div>
        {/if}
      {/each}
    </div>
  </div>
  <div class="text-toolbar">
    <button
      type="button"
      class="chip"
      class:active={editMode}
      onclick={() => (editMode = !editMode)}
    >
      ✎ {t("common.edit")}
    </button>
    {#if lowConfidenceCount > 0}
      <span class="chip warn-pill">
        {lowConfidenceCount} {t("ocr.lowConfidence")}
      </span>
    {/if}
    <button type="button" class="chip" onclick={copyAllWords}>
      {t("common.copy")}
    </button>
    <button type="button" class="chip" onclick={onClose}>{t("common.close")}</button>
  </div>
</div>

<style>
  .text-panel {
    position: fixed;
    inset: 0;
    z-index: 25;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 18px;
    background: rgba(20, 20, 20, 0.45);
    cursor: default;
    font-size: calc(14px * var(--zf-ui-scale, 1));
  }
  .image-frame {
    position: relative;
    display: inline-block;
    max-width: 70vw;
    max-height: 60vh;
    border-radius: 10px;
    overflow: hidden;
    box-shadow: 0 12px 48px rgba(0, 0, 0, 0.7);
  }
  .text-preview {
    display: block;
    max-width: 70vw;
    max-height: 60vh;
    user-select: none;
  }
  .words-layer {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  .word-wrap {
    position: absolute;
    pointer-events: auto;
  }
  .word-box {
    width: 100%;
    height: 100%;
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 18%, transparent);
    border: 2px solid color-mix(in srgb, var(--zf-accent, #4285f4) 75%, transparent);
    border-radius: 4px;
    padding: 0 2px;
    cursor: pointer;
    transition: background 0.1s, border-color 0.1s;
    box-sizing: border-box;
    display: flex;
    align-items: center;
  }
  .reduced-motion .word-box {
    transition: none;
  }
  .word-box:hover,
  .word-box.hover {
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 36%, transparent);
    border-color: var(--zf-accent, #4285f4);
  }
  .word-box.low-confidence {
    background: rgba(245, 158, 11, 0.28);
    border: 2px dashed #f59e0b;
  }
  .high-contrast .word-box {
    background: rgba(0, 0, 0, 0.7);
    border-color: #ffffff;
  }
  .high-contrast .word-box.low-confidence {
    background: rgba(255, 255, 0, 0.25);
    border-color: #ffff00;
  }
  .word-edit-trigger {
    position: absolute;
    top: -9px;
    right: -8px;
    width: 18px;
    height: 18px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.5);
    background: rgba(20, 22, 28, 0.92);
    color: #fbbf24;
    font-size: 11px;
    line-height: 1;
    display: grid;
    place-items: center;
    cursor: pointer;
    padding: 0;
  }
  .word-edit-input {
    position: absolute;
    pointer-events: auto;
    box-sizing: border-box;
    padding: 0 4px;
    border-radius: 4px;
    border: 2px solid #fbbf24;
    background: rgba(15, 17, 22, 0.96);
    color: #ffffff;
    font: 12px system-ui, sans-serif;
    min-width: 64px;
    z-index: 5;
  }
  .word-text {
    font: 12px system-ui, sans-serif;
    color: #f2f2f4;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    display: block;
    max-width: 100%;
  }
  .text-toolbar {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    justify-content: center;
    z-index: 1;
  }
  .chip {
    padding: 8px 16px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.28);
    background: rgba(30, 30, 32, 0.85);
    color: #f2f2f4;
    font-size: 0.95em;
    cursor: pointer;
  }
  .chip:hover {
    background: rgba(60, 60, 64, 0.9);
  }
  .chip.active {
    background: var(--zf-accent, #4285f4);
    border-color: var(--zf-accent, #4285f4);
    color: #ffffff;
  }
  .warn-pill {
    cursor: default;
    border-color: rgba(245, 158, 11, 0.7);
    background: rgba(120, 53, 15, 0.75);
    color: #fde68a;
  }
  :global(:focus-visible) {
    outline: 2px solid var(--zf-accent, #4285f4);
    outline-offset: 2px;
  }
</style>
