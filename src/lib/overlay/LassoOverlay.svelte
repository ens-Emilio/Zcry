<script lang="ts">
  // Lasso overlay (Canvas 2D). Pointer drag -> sampled path -> bounds on release.
  import { onMount, untrack } from "svelte";
  import {
    LassoPath,
    appendSampledPoint,
    drawPenStroke,
    drawSmoothLassoPath,
    type Point,
  } from "./lasso.ts";
  import { OverlayZoomCamera } from "./zoom.ts";
  import { backend } from "../ipc.ts";
  import { playSound } from "../sound.ts";
  import { showToast } from "../stores/index.svelte.ts";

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
  } = $props();

  let canvas: HTMLCanvasElement | undefined = $state();

  let path = new LassoPath(2);
  let dragging = $state(false);
  let penDragging = $state(false);
  let penStrokes: Point[][] = [];
  let activePenStroke: Point[] | null = null;
  let dpr = 1;
  let sourceCanvas: HTMLCanvasElement | null = null;
  let sourceImage: HTMLImageElement | null = null;
  let glowRafId: number | null = null;
  const zoomCamera = new OverlayZoomCamera({ scale: 2, lensDiameterPx: 156, borderWidthPx: 3, crosshair: true });

  let rafPending = false;

  function scheduleRedraw() {
    if (rafPending) return;
    rafPending = true;
    requestAnimationFrame(() => {
      rafPending = false;
      redraw();
    });
  }

  function stopGlowLoop() {
    if (glowRafId !== null) {
      cancelAnimationFrame(glowRafId);
      glowRafId = null;
    }
  }

  function startGlowLoop() {
    // Redraw is driven by pointer events via scheduleRedraw() for smooth WebKitGTK performance.
  }

  function resetSessionState() {
    dragging = false;
    penDragging = false;
    stopGlowLoop();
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

  onMount(() => {
    sourceCanvas = document.createElement("canvas");
    resize();
    loadSource();
    requestAnimationFrame(() => resize());
    window.addEventListener("resize", resize);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && (dragging || penDragging)) {
        resetSessionState();
        onCancel?.();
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
          showToast("Undone");
        } else if (penStrokes.length > 0) {
          e.preventDefault();
          penStrokes.pop();
          redraw();
          showToast("Undone");
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("resize", resize);
      window.removeEventListener("keydown", onKey);
      stopGlowLoop();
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

    if (!dragging) return;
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
    if (pts.length < 2) return;

    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.fillStyle = fillColor;
    drawSmoothLassoPath(ctx, pts, true);
    ctx.fill();

    // Fast two-pass glow (avoids WebKitGTK CPU shadowBlur stall on 1080p+ canvases)
    ctx.globalAlpha = 0.28;
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = strokeWidth + 8;
    ctx.stroke();

    ctx.globalAlpha = 1;
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = strokeWidth + 1;
    ctx.stroke();
    ctx.restore();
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
    // KWin may deliver the first pointerdown before the canvas was laid out: ensure size
    if (canvas && (canvas.width === 0 || canvas.height === 0)) resize();
    // A freshly created overlay window mounts this page before it is mapped,
    // so innerWidth/Height were 0 at resize() time: re-measure now.
    if (canvas && (canvas.width === 0 || canvas.height === 0)) resize();

    if (penEnabled && e.ctrlKey && !e.altKey && !e.shiftKey) {
      penDragging = true;
      activePenStroke = [{ x: e.clientX, y: e.clientY }];
      playSound("tap");
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      redraw();
      return;
    }

    void backend.debugLog(`lasso down at ${e.clientX},${e.clientY} canvas ${canvas?.width}x${canvas?.height}`);
    dragging = true;
    playSound("tap");
    path = new LassoPath(sampleDistancePx);
    path.add({ x: e.clientX, y: e.clientY });
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    startGlowLoop();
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
    if (!dragging) return;
    for (const ev of pointerEventsFor(e)) {
      path.add({ x: ev.clientX, y: ev.clientY });
    }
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
    stopGlowLoop();
    zoomCamera.reset();
    // guard: single point = accidental tap / WebKit lost pointermove -> ignore, don't close
    if (path.points.length < 2) {
      void backend.debugLog(`lasso up, pts=${path.points.length} ignored (tap)`);
      redraw();
      return;
    }
    const bounds = path.bounds();
    void backend.debugLog(`lasso up, pts=${path.points.length}, bounds=${JSON.stringify(bounds)}`);
    if (bounds && Math.hypot(bounds.width, bounds.height) >= minDiagonalPx) {
      playSound("selection_done");
      onComplete(bounds, [...path.points]);
    } else {
      redraw();
      onCancel?.();
    }
  }
</script>

<canvas
  bind:this={canvas}
  class="lasso-canvas"
  onpointerdown={onPointerDown}
  onpointerup={onPointerUp}
  onpointermove={onPointerMove}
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
    stopGlowLoop();
    zoomCamera.reset();
    path = new LassoPath(sampleDistancePx);
    redraw();
    onCancel?.();
  }}
></canvas>

<style>
  .lasso-canvas {
    position: fixed;
    inset: 0;
    z-index: 30;
    cursor: crosshair;
    touch-action: none;
    pointer-events: auto;
    display: block;
  }
</style>
