<script lang="ts">
  // Selection overlay (Canvas 2D): Freehand Lasso + Adjustable Rectangle with handles & keyboard nudge.
  import { onMount, untrack } from "svelte";
  import {
    LassoPath,
    appendSampledPoint,
    drawPenStroke,
    drawSelectionRect,
    drawSmoothLassoPath,
    hitTestRectHandle,
    normalizeRect,
    nudgeRect,
    rectFromDragCorners,
    rectToPolygon,
    resizeRectByHandle,
    type AspectRatioLock,
    type NudgeDirection,
    type Point,
    type RectHandle,
    type SelectionRect,
  } from "./lasso.ts";
  import { OverlayZoomCamera } from "./zoom.ts";
  import { backend } from "../ipc.ts";
  import { formatDimensions, t } from "../i18n.ts";
  import { playSound } from "../sound.ts";
  import {
    a11yAnnouncement,
    announceA11y,
    settings,
    showToast,
  } from "../stores/index.svelte.ts";

  let {
    onComplete,
    onCancel,
    minDiagonalPx = 12,
    sampleDistancePx = 2,
    strokeColor = "#4285f4",
    strokeWidth = 4,
    fillColor = "rgba(66, 133, 244, 0.12)",
    zoomEnabled = false,
    penEnabled = true,
    sourceDataUrl = "",
    initialMode = "lasso",
  }: {
    onComplete: (bounds: { x: number; y: number; width: number; height: number }, path: Point[]) => void;
    onCancel?: () => void;
    minDiagonalPx?: number;
    sampleDistancePx?: number;
    strokeColor?: string;
    strokeWidth?: number;
    fillColor?: string;
    zoomEnabled?: boolean;
    penEnabled?: boolean;
    sourceDataUrl?: string;
    initialMode?: "lasso" | "rect";
  } = $props();

  let canvas: HTMLCanvasElement | undefined = $state();

  let selectionMode = $state<"lasso" | "rect">(untrack(() => initialMode));
  let aspectLock = $state<AspectRatioLock>("free");
  let pendingRect = $state<SelectionRect | null>(null);
  let activeHandle = $state<RectHandle | null>(null);
  let dragAnchor = $state<Point | null>(null);
  let lastPointer = $state<Point | null>(null);
  let hoverCursor = $state<string>("crosshair");

  let path = new LassoPath(2);
  let dragging = $state(false);
  let penDragging = $state(false);
  let penStrokes: Point[][] = [];
  let activePenStroke: Point[] | null = null;
  let dpr = 1;
  let sourceCanvas: HTMLCanvasElement | null = null;
  let sourceImage: HTMLImageElement | null = null;
  let rafPending = false;
  const zoomCamera = new OverlayZoomCamera({
    scale: 2,
    lensDiameterPx: 156,
    borderWidthPx: 3,
    crosshair: true,
  });

  const effectiveStrokeColor = $derived(settings.highContrast ? "#ffff00" : strokeColor);
  const effectiveFillColor = $derived(
    settings.highContrast ? "rgba(255, 255, 0, 0.18)" : fillColor
  );
  const effectiveStrokeWidth = $derived(
    settings.highContrast ? Math.max(strokeWidth, 4) : strokeWidth
  );
  const uiScale = $derived(Math.max(0.85, Math.min(1.5, settings.uiScale || 1)));

  let liveBounds = $state<SelectionRect | null>(null);

  function viewport() {
    return {
      width: Math.max(1, window.innerWidth),
      height: Math.max(1, window.innerHeight),
    };
  }

  function scheduleRedraw() {
    if (rafPending) return;
    rafPending = true;
    requestAnimationFrame(() => {
      rafPending = false;
      redraw();
    });
  }

  function resetSessionState() {
    dragging = false;
    penDragging = false;
    pendingRect = null;
    activeHandle = null;
    dragAnchor = null;
    lastPointer = null;
    liveBounds = null;
    hoverCursor = "crosshair";
    path = new LassoPath(sampleDistancePx);
    penStrokes = [];
    activePenStroke = null;
    zoomCamera.reset();
    if (sourceCanvas) {
      const sctx = sourceCanvas.getContext("2d");
      sctx?.clearRect(0, 0, sourceCanvas.width, sourceCanvas.height);
    }
    redraw();
  }

  function resize() {
    if (!canvas) return;
    dpr = window.devicePixelRatio || 1;
    canvas.width = window.innerWidth * dpr;
    canvas.height = window.innerHeight * dpr;
    canvas.style.width = `${window.innerWidth}px`;
    canvas.style.height = `${window.innerHeight}px`;
    if (sourceCanvas) {
      sourceCanvas.width = window.innerWidth;
      sourceCanvas.height = window.innerHeight;
      if (sourceImage?.complete) drawSource();
    }
    redraw();
  }

  function drawSource() {
    if (!sourceCanvas || !sourceImage) return;
    const ctx = sourceCanvas.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, sourceCanvas.width, sourceCanvas.height);
    ctx.drawImage(sourceImage, 0, 0, sourceCanvas.width, sourceCanvas.height);
  }

  function loadSource() {
    if (!sourceDataUrl || !sourceCanvas) {
      sourceImage = null;
      return;
    }
    const img = new Image();
    sourceImage = img;
    img.onload = () => {
      if (sourceImage !== img) return;
      drawSource();
      redraw();
    };
    img.src = sourceDataUrl;
  }

  $effect(() => {
    const url = sourceDataUrl;
    untrack(() => {
      void url;
      resetSessionState();
      loadSource();
    });
  });

  function cursorForHandle(handle: RectHandle | null): string {
    switch (handle) {
      case "nw":
      case "se":
        return "nwse-resize";
      case "ne":
      case "sw":
        return "nesw-resize";
      case "n":
      case "s":
        return "ns-resize";
      case "e":
      case "w":
        return "ew-resize";
      case "move":
        return "move";
      default:
        return "crosshair";
    }
  }

  function confirmPendingRect() {
    if (!pendingRect) return;
    const norm = normalizeRect(pendingRect);
    if (Math.hypot(norm.width, norm.height) < minDiagonalPx) return;
    playSound("selection_done");
    announceA11y(
      t("capture.a11ySelected", {
        width: Math.round(norm.width),
        height: Math.round(norm.height),
        x: Math.round(norm.x),
        y: Math.round(norm.y),
      })
    );
    const poly = rectToPolygon(norm);
    pendingRect = null;
    liveBounds = null;
    onComplete(norm, poly);
  }

  function setMode(nextMode: "lasso" | "rect") {
    selectionMode = nextMode;
    pendingRect = null;
    activeHandle = null;
    liveBounds = null;
    dragging = false;
    hoverCursor = "crosshair";
    redraw();
  }

  function setAspectLock(lock: AspectRatioLock) {
    aspectLock = lock;
    if (pendingRect && lock !== "free") {
      pendingRect = resizeRectByHandle(
        pendingRect,
        "se",
        { x: 0, y: 0 },
        { lock, viewport: viewport(), minSize: Math.max(8, minDiagonalPx) }
      );
      liveBounds = pendingRect;
      announceA11y(
        t("capture.a11yResized", {
          width: Math.round(pendingRect.width),
          height: Math.round(pendingRect.height),
        })
      );
      redraw();
    }
  }

  onMount(() => {
    sourceCanvas = document.createElement("canvas");
    resize();
    loadSource();
    requestAnimationFrame(() => resize());
    window.addEventListener("resize", resize);

    const onKey = (e: KeyboardEvent) => {
      const targetTag = (e.target as HTMLElement | null)?.tagName;
      if (targetTag === "INPUT" || targetTag === "TEXTAREA" || targetTag === "SELECT") {
        return;
      }

      if (e.key === "Escape") {
        if (dragging || penDragging) {
          e.stopPropagation();
          resetSessionState();
          onCancel?.();
          return;
        }
        if (pendingRect) {
          e.preventDefault();
          e.stopPropagation();
          pendingRect = null;
          activeHandle = null;
          liveBounds = null;
          redraw();
          return;
        }
      }

      if (e.key === "Enter" && pendingRect) {
        e.preventDefault();
        e.stopPropagation();
        confirmPendingRect();
        return;
      }

      if (!e.ctrlKey && !e.metaKey && !e.altKey && !dragging) {
        if (e.key.toLowerCase() === "r") {
          e.preventDefault();
          setMode("rect");
          return;
        }
        if (e.key.toLowerCase() === "l") {
          e.preventDefault();
          setMode("lasso");
          return;
        }
      }

      const dirMap: Record<string, NudgeDirection> = {
        ArrowLeft: "left",
        ArrowRight: "right",
        ArrowUp: "up",
        ArrowDown: "down",
      };
      const dir = dirMap[e.key];
      if (dir && pendingRect) {
        e.preventDefault();
        e.stopPropagation();
        const stepPx = e.shiftKey ? 10 : 1;
        const nudgeMode = e.altKey ? "resize" : "move";
        pendingRect = nudgeRect(pendingRect, dir, {
          stepPx,
          mode: nudgeMode,
          lock: aspectLock,
          viewport: viewport(),
          minSize: Math.max(8, minDiagonalPx),
        });
        liveBounds = pendingRect;
        announceA11y(
          nudgeMode === "move"
            ? t("capture.a11yMoved", {
                x: Math.round(pendingRect.x),
                y: Math.round(pendingRect.y),
                width: Math.round(pendingRect.width),
                height: Math.round(pendingRect.height),
              })
            : t("capture.a11yResized", {
                width: Math.round(pendingRect.width),
                height: Math.round(pendingRect.height),
              })
        );
        redraw();
        return;
      }

      if (
        penEnabled &&
        (e.ctrlKey || e.metaKey) &&
        !e.altKey &&
        !e.shiftKey &&
        e.key.toLowerCase() === "z"
      ) {
        if (penDragging && activePenStroke) {
          e.preventDefault();
          penDragging = false;
          activePenStroke = null;
          redraw();
          showToast(t("common.reset"));
        } else if (penStrokes.length > 0) {
          e.preventDefault();
          penStrokes.pop();
          redraw();
          showToast(t("common.reset"));
        }
      }
    };

    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("resize", resize);
      window.removeEventListener("keydown", onKey);
      zoomCamera.reset();
      sourceImage = null;
      sourceCanvas = null;
    };
  });

  function redraw() {
    const c = canvas;
    if (!c) return;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, window.innerWidth, window.innerHeight);

    for (const stroke of penStrokes) {
      drawPenStroke(ctx, stroke);
    }
    if (penDragging && activePenStroke) {
      drawPenStroke(ctx, activePenStroke);
    }

    if (selectionMode === "rect" && pendingRect) {
      drawSelectionRect(ctx, pendingRect, {
        strokeColor: effectiveStrokeColor,
        fillColor: effectiveFillColor,
        lineWidth: Math.max(2, effectiveStrokeWidth * 0.6),
        handleSize: settings.highContrast ? 10 : 8,
        showHandles: !dragging || activeHandle !== null,
      });
    }

    if (dragging && selectionMode === "lasso") {
      const pts = path.points;
      const point = pts[pts.length - 1];
      if (zoomEnabled && sourceCanvas && point) {
        ctx.save();
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        zoomCamera.setSource(sourceCanvas);
        zoomCamera.setContext(ctx);
        zoomCamera.drawAt(point);
        ctx.restore();
      }
      if (pts.length >= 2) {
        ctx.save();
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.fillStyle = effectiveFillColor;
        drawSmoothLassoPath(ctx, pts, true);
        ctx.fill();

        ctx.globalAlpha = settings.highContrast ? 0.45 : 0.28;
        ctx.strokeStyle = effectiveStrokeColor;
        ctx.lineWidth = effectiveStrokeWidth + 8;
        ctx.stroke();

        ctx.globalAlpha = 1;
        ctx.strokeStyle = effectiveStrokeColor;
        ctx.lineWidth = effectiveStrokeWidth + 1;
        ctx.stroke();
        ctx.restore();
      }
    } else if (dragging && selectionMode === "rect" && zoomEnabled && sourceCanvas && lastPointer) {
      ctx.save();
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      zoomCamera.setSource(sourceCanvas);
      zoomCamera.setContext(ctx);
      zoomCamera.drawAt(lastPointer);
      ctx.restore();
    }
  }

  function pointerEventsFor(e: PointerEvent): PointerEvent[] {
    if (typeof e.getCoalescedEvents === "function") {
      const coalesced = e.getCoalescedEvents();
      if (coalesced.length > 0) return coalesced;
    }
    return [e];
  }

  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0) return;
    if (canvas && (canvas.width === 0 || canvas.height === 0)) resize();

    if (penEnabled && e.ctrlKey && !e.altKey && !e.shiftKey) {
      penDragging = true;
      activePenStroke = [{ x: e.clientX, y: e.clientY }];
      playSound("tap");
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      redraw();
      return;
    }

    const pt = { x: e.clientX, y: e.clientY };
    lastPointer = pt;

    if (selectionMode === "rect") {
      if (pendingRect) {
        const hit = hitTestRectHandle(pendingRect, pt, 12);
        if (hit) {
          activeHandle = hit;
          dragAnchor = pt;
          dragging = true;
          playSound("tap");
          (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
          redraw();
          return;
        }
      }
      activeHandle = null;
      dragAnchor = pt;
      pendingRect = { x: pt.x, y: pt.y, width: 0, height: 0 };
      liveBounds = pendingRect;
      dragging = true;
      playSound("tap");
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      redraw();
      return;
    }

    void backend.debugLog(
      `lasso down at ${e.clientX},${e.clientY} canvas ${canvas?.width}x${canvas?.height}`
    );
    dragging = true;
    playSound("tap");
    path = new LassoPath(sampleDistancePx);
    path.add(pt);
    liveBounds = path.bounds();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    redraw();
  }

  function onPointerMove(e: PointerEvent) {
    if (penDragging && activePenStroke) {
      for (const ev of pointerEventsFor(e)) {
        appendSampledPoint(activePenStroke, { x: ev.clientX, y: ev.clientY }, sampleDistancePx);
      }
      scheduleRedraw();
      return;
    }

    const pt = { x: e.clientX, y: e.clientY };

    if (!dragging) {
      if (selectionMode === "rect" && pendingRect) {
        hoverCursor = cursorForHandle(hitTestRectHandle(pendingRect, pt, 12));
      } else {
        hoverCursor = "crosshair";
      }
      return;
    }

    lastPointer = pt;

    if (selectionMode === "rect" && dragAnchor) {
      if (activeHandle && pendingRect) {
        const delta = { x: pt.x - dragAnchor.x, y: pt.y - dragAnchor.y };
        dragAnchor = pt;
        pendingRect = resizeRectByHandle(pendingRect, activeHandle, delta, {
          lock: aspectLock,
          viewport: viewport(),
          minSize: Math.max(8, minDiagonalPx),
        });
      } else {
        pendingRect = rectFromDragCorners(dragAnchor, pt, aspectLock, viewport());
      }
      liveBounds = pendingRect;
      scheduleRedraw();
      return;
    }

    for (const ev of pointerEventsFor(e)) {
      path.add({ x: ev.clientX, y: ev.clientY });
    }
    liveBounds = path.bounds();
    scheduleRedraw();
  }

  function onPointerUp(e: PointerEvent) {
    (e.currentTarget as HTMLElement).releasePointerCapture?.(e.pointerId);

    if (penDragging) {
      penDragging = false;
      if (activePenStroke && activePenStroke.length >= 2) {
        penStrokes.push(activePenStroke);
      }
      activePenStroke = null;
      redraw();
      return;
    }

    if (!dragging) return;
    dragging = false;
    zoomCamera.reset();

    if (selectionMode === "rect") {
      const wasAdjusting = activeHandle !== null;
      activeHandle = null;
      dragAnchor = null;
      if (pendingRect && Math.hypot(pendingRect.width, pendingRect.height) >= minDiagonalPx) {
        const norm = normalizeRect(pendingRect);
        pendingRect = norm;
        liveBounds = norm;
        announceA11y(
          wasAdjusting
            ? t("capture.a11yResized", {
                width: Math.round(norm.width),
                height: Math.round(norm.height),
              })
            : t("capture.a11ySelected", {
                width: Math.round(norm.width),
                height: Math.round(norm.height),
                x: Math.round(norm.x),
                y: Math.round(norm.y),
              })
        );
      } else {
        pendingRect = null;
        liveBounds = null;
      }
      redraw();
      return;
    }

    if (path.points.length < 2) {
      void backend.debugLog(`lasso up, pts=${path.points.length} ignored (tap)`);
      liveBounds = null;
      redraw();
      return;
    }
    const bounds = path.bounds();
    void backend.debugLog(`lasso up, pts=${path.points.length}, bounds=${JSON.stringify(bounds)}`);
    if (bounds && Math.hypot(bounds.width, bounds.height) >= minDiagonalPx) {
      playSound("selection_done");
      announceA11y(
        t("capture.a11ySelected", {
          width: Math.round(bounds.width),
          height: Math.round(bounds.height),
          x: Math.round(bounds.x),
          y: Math.round(bounds.y),
        })
      );
      liveBounds = null;
      onComplete(bounds, [...path.points]);
    } else {
      liveBounds = null;
      redraw();
      onCancel?.();
    }
  }

  function onDoubleClick(e: MouseEvent) {
    if (selectionMode === "rect" && pendingRect) {
      const hit = hitTestRectHandle(pendingRect, { x: e.clientX, y: e.clientY }, 12);
      if (hit) {
        confirmPendingRect();
      }
    }
  }
</script>

<div
  class="lasso-hud-root"
  class:high-contrast={settings.highContrast}
  class:reduced-motion={settings.reducedMotion}
  style="--zf-ui-scale: {uiScale};"
>
  <div
    class="mode-hud"
    role="toolbar"
    tabindex="-1"
    aria-label={t("cmd.captureRegion")}
    onpointerdown={(e) => e.stopPropagation()}
  >
    <button
      type="button"
      class="hud-pill"
      class:active={selectionMode === "lasso"}
      aria-pressed={selectionMode === "lasso"}
      onclick={() => setMode("lasso")}
    >
      {t("capture.lasso")}
    </button>
    <button
      type="button"
      class="hud-pill"
      class:active={selectionMode === "rect"}
      aria-pressed={selectionMode === "rect"}
      onclick={() => setMode("rect")}
    >
      {t("capture.rect")}
    </button>

    {#if selectionMode === "rect"}
      <span class="hud-sep" aria-hidden="true">|</span>
      {#each [
        { id: "free", label: t("capture.aspectFree") },
        { id: "1:1", label: t("capture.aspect1x1") },
        { id: "4:3", label: t("capture.aspect4x3") },
        { id: "16:9", label: t("capture.aspect16x9") },
      ] as ratio (ratio.id)}
        <button
          type="button"
          class="hud-pill"
          class:active={aspectLock === ratio.id}
          aria-pressed={aspectLock === ratio.id}
          onclick={() => setAspectLock(ratio.id as AspectRatioLock)}
        >
          {ratio.label}
        </button>
      {/each}
    {/if}

    {#if liveBounds && liveBounds.width >= 1 && liveBounds.height >= 1}
      <span class="hud-dims">
        {formatDimensions(liveBounds.width, liveBounds.height)}
      </span>
    {/if}

    {#if selectionMode === "rect" && pendingRect && Math.hypot(pendingRect.width, pendingRect.height) >= minDiagonalPx}
      <button type="button" class="hud-pill primary" onclick={confirmPendingRect}>
        ✓ {t("common.confirm")}
      </button>
      <button
        type="button"
        class="hud-pill"
        onclick={() => {
          pendingRect = null;
          liveBounds = null;
          redraw();
        }}
      >
        {t("common.reset")}
      </button>
    {/if}
  </div>

  {#if liveBounds && (dragging || pendingRect) && liveBounds.width >= 2 && liveBounds.height >= 2}
    <div
      class="floating-dims"
      style="left: {Math.min(window.innerWidth - 140, Math.max(8, liveBounds.x + liveBounds.width + 10))}px; top: {Math.min(window.innerHeight - 36, Math.max(56, liveBounds.y + liveBounds.height - 24))}px;"
    >
      {formatDimensions(liveBounds.width, liveBounds.height)}
    </div>
  {/if}

  <div class="sr-only" aria-live={a11yAnnouncement.politeness} aria-atomic="true" data-seq={a11yAnnouncement.seq}>
    {a11yAnnouncement.message}
  </div>
</div>

<canvas
  bind:this={canvas}
  class="lasso-canvas"
  style="cursor: {hoverCursor};"
  onpointerdown={onPointerDown}
  onpointerup={onPointerUp}
  onpointermove={onPointerMove}
  ondblclick={onDoubleClick}
  onpointercancel={(e) => {
    (e.currentTarget as HTMLElement).releasePointerCapture?.(e.pointerId);
    if (penDragging) {
      penDragging = false;
      activePenStroke = null;
      redraw();
      return;
    }
    if (!dragging) return;
    dragging = false;
    activeHandle = null;
    dragAnchor = null;
    zoomCamera.reset();
    path = new LassoPath(sampleDistancePx);
    liveBounds = pendingRect;
    redraw();
    if (!pendingRect) onCancel?.();
  }}
></canvas>

<style>
  .lasso-canvas {
    position: fixed;
    inset: 0;
    z-index: 30;
    touch-action: none;
    pointer-events: auto;
    display: block;
  }
  .lasso-hud-root {
    position: fixed;
    inset: 0;
    pointer-events: none;
    z-index: 36;
    font-size: calc(13px * var(--zf-ui-scale, 1));
  }
  .mode-hud {
    position: fixed;
    top: 14px;
    left: 50%;
    transform: translateX(-50%);
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
    justify-content: center;
    padding: 5px 8px;
    border-radius: 999px;
    background: rgba(18, 20, 26, 0.9);
    border: 1px solid rgba(255, 255, 255, 0.18);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
    color: #f4f4f5;
    max-width: 94vw;
  }
  .high-contrast .mode-hud {
    background: #000000;
    color: #ffffff;
    border: 2px solid #ffffff;
  }
  .hud-pill {
    padding: 5px 10px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.2);
    background: rgba(255, 255, 255, 0.08);
    color: inherit;
    font-size: 0.9em;
    cursor: pointer;
    white-space: nowrap;
  }
  .hud-pill.active {
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 30%, rgba(255, 255, 255, 0.08));
    border-color: var(--zf-accent, #4285f4);
  }
  .hud-pill.primary {
    background: var(--zf-accent, #4285f4);
    border-color: var(--zf-accent, #4285f4);
    color: #ffffff;
    font-weight: 600;
  }
  .high-contrast .hud-pill.active,
  .high-contrast .hud-pill.primary {
    background: #ffff00;
    border-color: #ffff00;
    color: #000000;
    font-weight: 700;
  }
  .hud-sep {
    opacity: 0.35;
    padding: 0 2px;
  }
  .hud-dims,
  .floating-dims {
    padding: 3px 9px;
    border-radius: 999px;
    background: rgba(0, 0, 0, 0.78);
    border: 1px solid rgba(255, 255, 255, 0.24);
    color: #f8fafc;
    font-variant-numeric: tabular-nums;
    font-size: 0.88em;
    white-space: nowrap;
  }
  .floating-dims {
    position: fixed;
    pointer-events: none;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
  .reduced-motion * {
    transition: none !important;
    animation: none !important;
  }
</style>
