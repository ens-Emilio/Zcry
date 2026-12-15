<script lang="ts">
  import { onMount } from "svelte";
  import { formatDimensions, getLocale, t } from "../i18n.ts";
  import { settings } from "../stores/index.svelte.ts";
  import {
    drawSelectionRect,
    drawSmoothLassoPath,
    LassoPath,
    nudgeRect,
    rectFromDragCorners,
    type Point,
    type SelectionRect,
  } from "./lasso.ts";

  let { onDone }: { onDone: () => void } = $props();

  let step = $state<1 | 2>(1);
  let practiceMode = $state<"lasso" | "rect">("rect");
  let canvasEl: HTMLCanvasElement | undefined = $state();
  let dragging = $state(false);
  let startPt = $state<Point | null>(null);
  let lasso = new LassoPath(2);
  let rect = $state<SelectionRect | null>(null);
  let lastShortcut = $state("");
  let practicedSelection = $state(false);
  let practicedShortcut = $state(false);

  const isPt = $derived(getLocale() === "pt-BR");

  function drawSampleScene(ctx: CanvasRenderingContext2D, w: number, h: number) {
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = settings.highContrast ? "#000000" : "#151820";
    ctx.fillRect(0, 0, w, h);

    // Sample card to circle/select
    ctx.fillStyle = settings.highContrast ? "#111111" : "#1f2430";
    ctx.strokeStyle = settings.highContrast ? "#ffffff" : "rgba(255,255,255,0.22)";
    ctx.lineWidth = 1.5;
    ctx.fillRect(20, 20, w - 40, h - 40);
    ctx.strokeRect(20, 20, w - 40, h - 40);

    // Simulated text lines
    ctx.fillStyle = "#e2e8f0";
    ctx.font = "600 13px system-ui, sans-serif";
    ctx.fillText("ZeroFlow Sample Target", 36, 50);
    ctx.fillStyle = "rgba(226, 232, 240, 0.72)";
    ctx.font = "12px system-ui, sans-serif";
    ctx.fillText("Drag here to practice selection", 36, 74);

    // Simulated QR target box
    ctx.strokeStyle = "#60a5fa";
    ctx.strokeRect(w - 92, 40, 52, 52);
    ctx.fillStyle = "#60a5fa";
    ctx.fillRect(w - 84, 48, 14, 14);
    ctx.fillRect(w - 62, 48, 14, 14);
    ctx.fillRect(w - 84, 70, 14, 14);

    // Hint chips
    ctx.fillStyle = "rgba(66, 133, 244, 0.2)";
    ctx.fillRect(36, 108, 110, 28);
    ctx.fillStyle = "#93c5fd";
    ctx.fillText("Ctrl+C / Enter", 46, 126);
  }

  function redrawCanvas() {
    if (!canvasEl) return;
    const ctx = canvasEl.getContext("2d");
    if (!ctx) return;
    drawSampleScene(ctx, canvasEl.width, canvasEl.height);

    if (practiceMode === "lasso" && lasso.points.length >= 2) {
      ctx.save();
      ctx.strokeStyle = settings.highContrast ? "#ffff00" : "#4285f4";
      ctx.fillStyle = "rgba(66, 133, 244, 0.16)";
      ctx.lineWidth = 3;
      drawSmoothLassoPath(ctx, lasso.points, !dragging);
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    } else if (rect && rect.width > 0 && rect.height > 0) {
      drawSelectionRect(ctx, rect, {
        strokeColor: settings.highContrast ? "#ffff00" : "#4285f4",
        showHandles: !dragging,
      });
    }
  }

  function resetPractice() {
    dragging = false;
    startPt = null;
    lasso = new LassoPath(2);
    rect = null;
    lastShortcut = "";
    practicedSelection = false;
    practicedShortcut = false;
    redrawCanvas();
  }

  function canvasPoint(e: PointerEvent): Point {
    const r = canvasEl!.getBoundingClientRect();
    return {
      x: Math.max(0, Math.min(canvasEl!.width, e.clientX - r.left)),
      y: Math.max(0, Math.min(canvasEl!.height, e.clientY - r.top)),
    };
  }

  function onPointerDown(e: PointerEvent) {
    if (!canvasEl) return;
    const pt = canvasPoint(e);
    dragging = true;
    startPt = pt;
    if (practiceMode === "lasso") {
      lasso = new LassoPath(2);
      lasso.add(pt);
      rect = null;
    } else {
      rect = { x: pt.x, y: pt.y, width: 0, height: 0 };
    }
    canvasEl.setPointerCapture(e.pointerId);
    redrawCanvas();
  }

  function onPointerMove(e: PointerEvent) {
    if (!dragging || !canvasEl || !startPt) return;
    const pt = canvasPoint(e);
    if (practiceMode === "lasso") {
      lasso.add(pt);
      const b = lasso.bounds();
      if (b) rect = b;
    } else {
      rect = rectFromDragCorners(startPt, pt, "free", {
        width: canvasEl.width,
        height: canvasEl.height,
      });
    }
    redrawCanvas();
  }

  function onPointerUp(e: PointerEvent) {
    if (!dragging || !canvasEl) return;
    dragging = false;
    canvasEl.releasePointerCapture?.(e.pointerId);
    if (practiceMode === "lasso") {
      const b = lasso.bounds();
      if (b && b.width >= 10 && b.height >= 10) {
        rect = b;
        practicedSelection = true;
      }
    } else if (rect && rect.width >= 10 && rect.height >= 10) {
      practicedSelection = true;
    }
    redrawCanvas();
  }

  function onPracticeKeydown(e: KeyboardEvent) {
    if (step !== 2) return;
    const dirMap: Record<string, "left" | "right" | "up" | "down"> = {
      ArrowLeft: "left",
      ArrowRight: "right",
      ArrowUp: "up",
      ArrowDown: "down",
    };
    const dir = dirMap[e.key];
    if (dir && rect && canvasEl) {
      e.preventDefault();
      rect = nudgeRect(rect, dir, {
        stepPx: e.shiftKey ? 10 : 1,
        mode: e.altKey ? "resize" : "move",
        viewport: { width: canvasEl.width, height: canvasEl.height },
      });
      practicedShortcut = true;
      lastShortcut = `${e.shiftKey ? "Shift+" : ""}${e.altKey ? "Alt+" : ""}${e.key}`;
      redrawCanvas();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && ["c", "t", "k", "r"].includes(e.key.toLowerCase())) {
      e.preventDefault();
      practicedShortcut = true;
      lastShortcut = `Ctrl+${e.key.toUpperCase()}`;
      return;
    }
    if (e.key === "Enter" || e.key === "Escape") {
      e.preventDefault();
      practicedShortcut = true;
      lastShortcut = e.key;
    }
  }

  $effect(() => {
    if (step === 2 && canvasEl) {
      redrawCanvas();
    }
  });

  onMount(() => {
    if (step === 2) redrawCanvas();
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="onb"
  class:high-contrast={settings.highContrast}
  class:reduced-motion={settings.reducedMotion}
  style="--zf-ui-scale: {Math.max(0.85, Math.min(1.5, settings.uiScale || 1))};"
  role="dialog"
  aria-modal="true"
  tabindex="-1"
  aria-label={t("app.name")}
  onkeydown={onPracticeKeydown}
>
  <div class="onb-card">
    <h1>{t("app.name")}</h1>

    {#if step === 1}
      <p class="subtitle">
        {isPt ? "Circule para pesquisar no Linux" : "Circle to Search for Linux"}
      </p>
      <ol>
        <li>
          {#if isPt}
            Pressione <kbd>{settings.hotkeyGesture}</kbd> em qualquer lugar para capturar a tela.
          {:else}
            Press <kbd>{settings.hotkeyGesture}</kbd> anywhere to capture the screen.
          {/if}
        </li>
        <li>
          {isPt
            ? "Desenhe um laco ou retangulo ao redor do que deseja capturar."
            : "Draw a lasso or rectangle around what you want to capture."}
        </li>
        <li>
          {t("cmd.searchVisual")} · {t("ocr.recognize")} · {t("translate.title")} · {t("music.identify")} · {t("cmd.scanQr")} · {t("common.copy")} · {t("common.save")}
        </li>
      </ol>
      <p class="muted">
        {isPt
          ? 'Conceda permissao de "Atalhos Globais" quando solicitado pelo portal.'
          : 'Grant "Global Shortcuts" permission when asked by the portal.'}
      </p>
      <div class="onb-actions">
        <button type="button" class="btn secondary" onclick={() => (step = 2)}>
          {t("settings.shortcutPractice")}
        </button>
        <button type="button" class="btn primary" onclick={onDone}>
          {t("common.ok")}
        </button>
      </div>
    {:else}
      <p class="subtitle">{t("settings.shortcutPractice")}</p>
      <div class="practice-bar">
        <button
          type="button"
          class="btn"
          class:primary={practiceMode === "lasso"}
          onclick={() => {
            practiceMode = "lasso";
            resetPractice();
          }}
        >
          {t("capture.lasso")}
        </button>
        <button
          type="button"
          class="btn"
          class:primary={practiceMode === "rect"}
          onclick={() => {
            practiceMode = "rect";
            resetPractice();
          }}
        >
          {t("capture.rect")}
        </button>
        <button type="button" class="btn secondary" onclick={resetPractice}>
          {t("common.reset")}
        </button>
      </div>

      <canvas
        bind:this={canvasEl}
        width="380"
        height="190"
        class="practice-canvas"
        tabindex="0"
        aria-label={t("settings.shortcutPractice")}
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerUp}
      ></canvas>

      <div class="practice-status" aria-live="polite">
        {#if rect && rect.width >= 10}
          <span class="pill ok">
            {formatDimensions(rect.width, rect.height)}
          </span>
        {:else}
          <span class="pill">
            {isPt ? "Arraste na tela acima" : "Drag on the canvas above"}
          </span>
        {/if}
        {#if lastShortcut}
          <span class="pill ok">{lastShortcut}</span>
        {:else}
          <span class="pill">Arrow / Shift+Arrow / Ctrl+C / Enter</span>
        {/if}
      </div>

      <p class="muted">
        {practicedSelection && practicedShortcut
          ? isPt
            ? "Otimo! Selecao e atalhos praticados."
            : "Great! Selection and shortcuts practiced."
          : isPt
            ? "Pratique desenhar uma regiao e usar as setas ou Ctrl+C."
            : "Try drawing a region and pressing Arrow keys or Ctrl+C."}
      </p>

      <div class="onb-actions">
        <button type="button" class="btn secondary" onclick={() => (step = 1)}>
          ← {t("common.cancel")}
        </button>
        <button type="button" class="btn primary" onclick={onDone}>
          {t("common.confirm")}
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .onb {
    position: fixed;
    inset: 0;
    display: grid;
    place-content: center;
    background: rgba(0, 0, 0, 0.78);
    color: #e4e4e7;
    text-align: center;
    z-index: 50;
    padding: 1.5rem;
    cursor: default;
    font-size: calc(14px * var(--zf-ui-scale, 1));
  }
  .onb-card {
    max-width: 32rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.7rem;
    padding: 1.5rem 1.8rem;
    border-radius: 16px;
    background: rgba(24, 26, 32, 0.96);
    border: 1px solid rgba(255, 255, 255, 0.16);
    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.6);
  }
  .high-contrast .onb-card {
    background: #000000;
    color: #ffffff;
    border: 2px solid #ffffff;
  }
  h1 {
    margin: 0;
    font-size: 1.6em;
  }
  .subtitle {
    margin: 0;
    font-weight: 600;
    opacity: 0.9;
  }
  ol {
    text-align: left;
    max-width: 28rem;
    margin: 0.2rem auto;
    line-height: 1.6;
  }
  kbd {
    background: #27272a;
    border: 1px solid #3f3f46;
    border-radius: 4px;
    padding: 1px 6px;
  }
  .muted {
    margin: 0;
    opacity: 0.7;
    font-size: 0.88em;
  }
  .practice-bar {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: center;
  }
  .practice-canvas {
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.25);
    cursor: crosshair;
    touch-action: none;
    max-width: 100%;
  }
  .practice-status {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: center;
  }
  .pill {
    padding: 3px 9px;
    border-radius: 999px;
    font-size: 0.82em;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.16);
  }
  .pill.ok {
    border-color: #22c55e;
    background: rgba(34, 197, 94, 0.18);
  }
  .onb-actions {
    display: flex;
    gap: 10px;
    margin-top: 0.4rem;
  }
  .btn {
    border-radius: 999px;
    padding: 0.52rem 1.2rem;
    font-weight: 600;
    cursor: pointer;
    border: 1px solid rgba(255, 255, 255, 0.24);
    background: rgba(255, 255, 255, 0.1);
    color: inherit;
  }
  .btn.primary {
    background: var(--zf-accent, #4285f4);
    border-color: var(--zf-accent, #4285f4);
    color: #fff;
  }
  .reduced-motion * {
    transition: none !important;
    animation: none !important;
  }
</style>
