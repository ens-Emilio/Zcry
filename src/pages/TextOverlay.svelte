<script lang="ts">
  import { onMount } from "svelte";
  import { accentCssValue, settings, type OcrWord } from "../lib/stores/index.svelte.ts";

  interface Props {
    words: OcrWord[];
    imageDataUrl: string;
    onClose: () => void;
    onSearch: (word: string) => void;
  }

  let { words, imageDataUrl, onClose, onSearch }: Props = $props();

  let hoveredIdx = $state<number | null>(null);
  let imgRef: HTMLImageElement | undefined = $state();
  let frame = $state({ naturalW: 0, naturalH: 0, renderW: 0, renderH: 0 });
  let accentCss = $derived(accentCssValue(settings.useSystemAccent));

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
      return [] as { word: OcrWord; index: number; style: string }[];
    }
    const scaleX = renderW / naturalW;
    const scaleY = renderH / naturalH;
    const result: { word: OcrWord; index: number; style: string }[] = [];
    for (let i = 0; i < words.length; i++) {
      const w = words[i]!;
      const x1 = Math.max(0, Math.min(naturalW, w.x));
      const y1 = Math.max(0, Math.min(naturalH, w.y));
      const x2 = Math.max(0, Math.min(naturalW, w.x + w.width));
      const y2 = Math.max(0, Math.min(naturalH, w.y + w.height));
      if (x2 <= x1 || y2 <= y1) continue;
      result.push({
        word: w,
        index: i,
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

  function handleClick(idx: number) {
    const w = words[idx];
    if (!w) return;
    onSearch(w.text);
    onClose(); // close after search like original
  }
</script>

<div class="text-panel" style="--zf-accent: {accentCss};">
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
        <button
          class="word-box {hoveredIdx === item.index ? 'hover' : ''}"
          style={item.style}
          onclick={() => handleClick(item.index)}
          onmouseenter={() => (hoveredIdx = item.index)}
          onmouseleave={() => (hoveredIdx = null)}
          title={item.word.text}
          aria-label="Search for '{item.word.text}'"
        >
          <span class="word-text">{item.word.text}</span>
        </button>
      {/each}
    </div>
  </div>
  <div class="text-toolbar">
    <button class="chip" onclick={onClose}>Close</button>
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
  .words-layer .word-box {
    position: absolute;
    pointer-events: auto;
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 18%, transparent);
    border: 2px solid color-mix(in srgb, var(--zf-accent, #4285f4) 75%, transparent);
    border-radius: 4px;
    padding: 0 2px;
    cursor: pointer;
    transition: background 0.1s, border-color 0.1s;
    box-sizing: border-box;
  }
  .words-layer .word-box:hover,
  .words-layer .word-box.hover {
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 36%, transparent);
    border-color: var(--zf-accent, #4285f4);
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
    z-index: 1;
  }
  .chip {
    padding: 9px 18px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.28);
    background: rgba(30, 30, 32, 0.85);
    color: #f2f2f4;
    font-size: 14px;
    cursor: pointer;
  }
  .chip:hover {
    background: rgba(60, 60, 64, 0.9);
  }
  :global(:focus-visible) {
    outline: 2px solid var(--zf-accent, #4285f4);
    outline-offset: 2px;
  }
</style>
