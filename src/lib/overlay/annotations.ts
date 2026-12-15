import {
  clampRect,
  normalizeRect,
  pointInRect,
  type Point,
  type SelectionRect,
  type ViewportBounds,
} from "./lasso.ts";

export type AnnotationKind = "arrow" | "rect" | "opaqueMask" | "stepMarker";

export interface ArrowAnnotation {
  id: string;
  kind: "arrow";
  start: Point;
  end: Point;
  color: string;
  strokeWidth: number;
}

export interface RectAnnotation {
  id: string;
  kind: "rect";
  x: number;
  y: number;
  width: number;
  height: number;
  color: string;
  strokeWidth: number;
  fillColor?: string;
}

export interface OpaqueMaskAnnotation {
  id: string;
  kind: "opaqueMask";
  x: number;
  y: number;
  width: number;
  height: number;
  fillColor: string;
  label?: string;
}

export interface StepMarkerAnnotation {
  id: string;
  kind: "stepMarker";
  center: Point;
  step: number;
  radius: number;
  color: string;
  textColor: string;
}

export type VectorAnnotation =
  | ArrowAnnotation
  | RectAnnotation
  | OpaqueMaskAnnotation
  | StepMarkerAnnotation;

export type AnnotationHandle = "body" | "start" | "end" | "nw" | "ne" | "se" | "sw";

export interface AnnotationHit {
  id: string;
  handle: AnnotationHandle;
}

export interface RenderAnnotationOptions {
  selectedId?: string | null;
  showSelectionHandles?: boolean;
  scaleX?: number;
  scaleY?: number;
}

export interface CompositeOptions {
  format?: "image/png" | "image/jpeg" | "image/webp";
  quality?: number;
  scaleX?: number;
  scaleY?: number;
}

let annotationSeq = 1;

export function nextAnnotationId(prefix = "ann"): string {
  return `${prefix}-${annotationSeq++}`;
}

export function nextStepNumber(annotations: readonly VectorAnnotation[]): number {
  let maxStep = 0;
  for (const ann of annotations) {
    if (ann.kind === "stepMarker" && ann.step > maxStep) {
      maxStep = ann.step;
    }
  }
  return maxStep + 1;
}

export function createArrowAnnotation(
  start: Point,
  end: Point,
  options: { id?: string; color?: string; strokeWidth?: number } = {}
): ArrowAnnotation {
  return {
    id: options.id ?? nextAnnotationId("arrow"),
    kind: "arrow",
    start: { ...start },
    end: { ...end },
    color: options.color ?? "#e53935",
    strokeWidth: options.strokeWidth ?? 3,
  };
}

export function createRectAnnotation(
  rect: SelectionRect,
  options: { id?: string; color?: string; strokeWidth?: number; fillColor?: string } = {}
): RectAnnotation {
  const n = normalizeRect(rect);
  return {
    id: options.id ?? nextAnnotationId("rect"),
    kind: "rect",
    x: n.x,
    y: n.y,
    width: n.width,
    height: n.height,
    color: options.color ?? "#e53935",
    strokeWidth: options.strokeWidth ?? 3,
    fillColor: options.fillColor,
  };
}

export function createOpaqueMaskAnnotation(
  rect: SelectionRect,
  options: { id?: string; fillColor?: string; label?: string } = {}
): OpaqueMaskAnnotation {
  const n = normalizeRect(rect);
  return {
    id: options.id ?? nextAnnotationId("mask"),
    kind: "opaqueMask",
    x: n.x,
    y: n.y,
    width: n.width,
    height: n.height,
    fillColor: ensureOpaqueColor(options.fillColor ?? "#0b0d10"),
    label: options.label,
  };
}

export function createStepMarkerAnnotation(
  center: Point,
  step: number,
  options: { id?: string; radius?: number; color?: string; textColor?: string } = {}
): StepMarkerAnnotation {
  return {
    id: options.id ?? nextAnnotationId("step"),
    kind: "stepMarker",
    center: { ...center },
    step,
    radius: options.radius ?? 14,
    color: options.color ?? "#e53935",
    textColor: options.textColor ?? "#ffffff",
  };
}

/**
 * Forces a CSS color into an opaque representation so masked pixels cannot
 * bleed through via alpha compositing.
 */
export function ensureOpaqueColor(color: string): string {
  const trimmed = color.trim();
  if (!trimmed || trimmed.toLowerCase() === "transparent") return "#000000";

  const hexMatch = trimmed.match(/^#([0-9a-f]{3,8})$/i);
  if (hexMatch) {
    const hex = hexMatch[1]!;
    if (hex.length === 4) {
      return `#${hex[0]}${hex[0]}${hex[1]}${hex[1]}${hex[2]}${hex[2]}`;
    }
    if (hex.length === 8) {
      return `#${hex.slice(0, 6)}`;
    }
    return trimmed;
  }

  const rgbaMatch = trimmed.match(
    /^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)(?:\s*,\s*[\d.]+)?\s*\)$/i
  );
  if (rgbaMatch) {
    const r = Math.min(255, Number(rgbaMatch[1]));
    const g = Math.min(255, Number(rgbaMatch[2]));
    const b = Math.min(255, Number(rgbaMatch[3]));
    return `rgb(${r}, ${g}, ${b})`;
  }

  return trimmed;
}

export function parseOpaqueRgb(color: string): [number, number, number] {
  const opaque = ensureOpaqueColor(color);
  const hexMatch = opaque.match(/^#([0-9a-f]{6})$/i);
  if (hexMatch) {
    const h = hexMatch[1]!;
    return [
      parseInt(h.slice(0, 2), 16),
      parseInt(h.slice(2, 4), 16),
      parseInt(h.slice(4, 6), 16),
    ];
  }
  const shortHex = opaque.match(/^#([0-9a-f]{3})$/i);
  if (shortHex) {
    const h = shortHex[1]!;
    return [
      parseInt(h[0]! + h[0]!, 16),
      parseInt(h[1]! + h[1]!, 16),
      parseInt(h[2]! + h[2]!, 16),
    ];
  }
  const rgbMatch = opaque.match(/^rgb\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)$/i);
  if (rgbMatch) {
    return [Number(rgbMatch[1]), Number(rgbMatch[2]), Number(rgbMatch[3])];
  }
  return [0, 0, 0];
}

function distanceSq(a: Point, b: Point): number {
  const dx = a.x - b.x;
  const dy = a.y - b.y;
  return dx * dx + dy * dy;
}

function distanceToSegmentSq(p: Point, a: Point, b: Point): number {
  const l2 = distanceSq(a, b);
  if (l2 === 0) return distanceSq(p, a);
  let t = ((p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)) / l2;
  t = Math.max(0, Math.min(1, t));
  const proj = {
    x: a.x + t * (b.x - a.x),
    y: a.y + t * (b.y - a.y),
  };
  return distanceSq(p, proj);
}

export function getAnnotationBounds(annotation: VectorAnnotation): SelectionRect {
  switch (annotation.kind) {
    case "arrow": {
      const minX = Math.min(annotation.start.x, annotation.end.x);
      const minY = Math.min(annotation.start.y, annotation.end.y);
      const maxX = Math.max(annotation.start.x, annotation.end.x);
      const maxY = Math.max(annotation.start.y, annotation.end.y);
      return {
        x: minX,
        y: minY,
        width: Math.max(1, maxX - minX),
        height: Math.max(1, maxY - minY),
      };
    }
    case "rect":
    case "opaqueMask":
      return normalizeRect(annotation);
    case "stepMarker":
      return {
        x: annotation.center.x - annotation.radius,
        y: annotation.center.y - annotation.radius,
        width: annotation.radius * 2,
        height: annotation.radius * 2,
      };
  }
}

export function hitTestAnnotation(
  annotation: VectorAnnotation,
  point: Point,
  tolerance = 8
): AnnotationHandle | null {
  const tolSq = tolerance * tolerance;

  switch (annotation.kind) {
    case "arrow": {
      if (distanceSq(point, annotation.start) <= tolSq) return "start";
      if (distanceSq(point, annotation.end) <= tolSq) return "end";
      const lineTol = tolerance + annotation.strokeWidth / 2;
      if (distanceToSegmentSq(point, annotation.start, annotation.end) <= lineTol * lineTol) {
        return "body";
      }
      return null;
    }
    case "rect":
    case "opaqueMask": {
      const r = normalizeRect(annotation);
      const corners: Record<"nw" | "ne" | "se" | "sw", Point> = {
        nw: { x: r.x, y: r.y },
        ne: { x: r.x + r.width, y: r.y },
        se: { x: r.x + r.width, y: r.y + r.height },
        sw: { x: r.x, y: r.y + r.height },
      };
      for (const [handle, corner] of Object.entries(corners) as [
        "nw" | "ne" | "se" | "sw",
        Point,
      ][]) {
        if (distanceSq(point, corner) <= tolSq) return handle;
      }
      if (annotation.kind === "opaqueMask") {
        return pointInRect(r, point, 2) ? "body" : null;
      }
      if (annotation.fillColor && pointInRect(r, point, 2)) {
        return "body";
      }
      const pad = tolerance + annotation.strokeWidth / 2;
      const inOuter = pointInRect(r, point, pad);
      const innerRect: SelectionRect = {
        x: r.x + pad,
        y: r.y + pad,
        width: Math.max(0, r.width - pad * 2),
        height: Math.max(0, r.height - pad * 2),
      };
      const strictlyInner =
        r.width > pad * 2 &&
        r.height > pad * 2 &&
        point.x > innerRect.x &&
        point.x < innerRect.x + innerRect.width &&
        point.y > innerRect.y &&
        point.y < innerRect.y + innerRect.height;
      return inOuter && !strictlyInner ? "body" : null;
    }
    case "stepMarker": {
      const r = annotation.radius + tolerance * 0.5;
      return distanceSq(point, annotation.center) <= r * r ? "body" : null;
    }
  }
}

export function hitTestAnnotations(
  annotations: readonly VectorAnnotation[],
  point: Point,
  tolerance = 8
): AnnotationHit | null {
  for (let i = annotations.length - 1; i >= 0; i--) {
    const ann = annotations[i]!;
    const handle = hitTestAnnotation(ann, point, tolerance);
    if (handle) return { id: ann.id, handle };
  }
  return null;
}

function clampPoint(p: Point, bounds?: ViewportBounds): Point {
  if (!bounds) return { ...p };
  return {
    x: Math.min(Math.max(0, p.x), bounds.width),
    y: Math.min(Math.max(0, p.y), bounds.height),
  };
}

export function moveAnnotation(
  annotation: VectorAnnotation,
  dx: number,
  dy: number,
  bounds?: ViewportBounds
): VectorAnnotation {
  switch (annotation.kind) {
    case "arrow": {
      let nextDx = dx;
      let nextDy = dy;
      if (bounds) {
        const minX = Math.min(annotation.start.x, annotation.end.x);
        const maxX = Math.max(annotation.start.x, annotation.end.x);
        const minY = Math.min(annotation.start.y, annotation.end.y);
        const maxY = Math.max(annotation.start.y, annotation.end.y);
        nextDx = Math.min(Math.max(-minX, dx), bounds.width - maxX);
        nextDy = Math.min(Math.max(-minY, dy), bounds.height - maxY);
      }
      return {
        ...annotation,
        start: { x: annotation.start.x + nextDx, y: annotation.start.y + nextDy },
        end: { x: annotation.end.x + nextDx, y: annotation.end.y + nextDy },
      };
    }
    case "rect":
    case "opaqueMask": {
      const moved: SelectionRect = {
        x: annotation.x + dx,
        y: annotation.y + dy,
        width: annotation.width,
        height: annotation.height,
      };
      const clamped = bounds ? clampRect(moved, bounds) : moved;
      return { ...annotation, ...clamped };
    }
    case "stepMarker": {
      const r = annotation.radius;
      const nextCenter = { x: annotation.center.x + dx, y: annotation.center.y + dy };
      if (bounds) {
        nextCenter.x = Math.min(Math.max(r, nextCenter.x), Math.max(r, bounds.width - r));
        nextCenter.y = Math.min(Math.max(r, nextCenter.y), Math.max(r, bounds.height - r));
      }
      return { ...annotation, center: nextCenter };
    }
  }
}

export function resizeAnnotationHandle(
  annotation: VectorAnnotation,
  handle: AnnotationHandle,
  targetPoint: Point,
  bounds?: ViewportBounds
): VectorAnnotation {
  if (handle === "body") return annotation;
  const pt = clampPoint(targetPoint, bounds);

  if (annotation.kind === "arrow") {
    if (handle === "start") return { ...annotation, start: pt };
    if (handle === "end") return { ...annotation, end: pt };
    return annotation;
  }

  if (annotation.kind === "rect" || annotation.kind === "opaqueMask") {
    const r = normalizeRect(annotation);
    let left = r.x;
    let top = r.y;
    let right = r.x + r.width;
    let bottom = r.y + r.height;
    const minSize = 4;

    if (handle === "nw" || handle === "sw") {
      left = Math.min(right - minSize, pt.x);
    }
    if (handle === "ne" || handle === "se") {
      right = Math.max(left + minSize, pt.x);
    }
    if (handle === "nw" || handle === "ne") {
      top = Math.min(bottom - minSize, pt.y);
    }
    if (handle === "sw" || handle === "se") {
      bottom = Math.max(top + minSize, pt.y);
    }

    return {
      ...annotation,
      x: left,
      y: top,
      width: Math.max(minSize, right - left),
      height: Math.max(minSize, bottom - top),
    };
  }

  return annotation;
}

function drawHandleDot(ctx: CanvasRenderingContext2D, p: Point, accent = "#1a73e8"): void {
  ctx.save();
  ctx.fillStyle = "#ffffff";
  ctx.strokeStyle = accent;
  ctx.lineWidth = 1.75;
  ctx.beginPath();
  ctx.arc(p.x, p.y, 4.5, 0, Math.PI * 2);
  ctx.fill();
  ctx.stroke();
  ctx.restore();
}

export function renderAnnotation(
  ctx: CanvasRenderingContext2D,
  annotation: VectorAnnotation,
  options: RenderAnnotationOptions = {}
): void {
  const sx = options.scaleX ?? 1;
  const sy = options.scaleY ?? 1;
  const strokeScale = (sx + sy) / 2;
  const isSelected =
    options.showSelectionHandles !== false && options.selectedId === annotation.id;

  ctx.save();
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = "source-over";

  switch (annotation.kind) {
    case "opaqueMask": {
      const r = normalizeRect(annotation);
      const x = r.x * sx;
      const y = r.y * sy;
      const w = r.width * sx;
      const h = r.height * sy;
      // Clear first so alpha compositing never leaves underlying pixels intact.
      ctx.clearRect(x, y, w, h);
      ctx.fillStyle = ensureOpaqueColor(annotation.fillColor);
      ctx.fillRect(x, y, w, h);

      if (isSelected) {
        ctx.strokeStyle = "#ffffff";
        ctx.lineWidth = 1.5;
        ctx.setLineDash([4, 3]);
        ctx.strokeRect(x, y, w, h);
        ctx.setLineDash([]);
        drawHandleDot(ctx, { x, y });
        drawHandleDot(ctx, { x: x + w, y });
        drawHandleDot(ctx, { x: x + w, y: y + h });
        drawHandleDot(ctx, { x, y: y + h });
      }
      break;
    }
    case "rect": {
      const r = normalizeRect(annotation);
      const x = r.x * sx;
      const y = r.y * sy;
      const w = r.width * sx;
      const h = r.height * sy;
      if (annotation.fillColor) {
        ctx.fillStyle = annotation.fillColor;
        ctx.fillRect(x, y, w, h);
      }
      ctx.strokeStyle = annotation.color;
      ctx.lineWidth = Math.max(1, annotation.strokeWidth * strokeScale);
      ctx.lineJoin = "round";
      ctx.strokeRect(x, y, w, h);

      if (isSelected) {
        drawHandleDot(ctx, { x, y });
        drawHandleDot(ctx, { x: x + w, y });
        drawHandleDot(ctx, { x: x + w, y: y + h });
        drawHandleDot(ctx, { x, y: y + h });
      }
      break;
    }
    case "arrow": {
      const x1 = annotation.start.x * sx;
      const y1 = annotation.start.y * sy;
      const x2 = annotation.end.x * sx;
      const y2 = annotation.end.y * sy;
      const sw = Math.max(1.5, annotation.strokeWidth * strokeScale);
      const angle = Math.atan2(y2 - y1, x2 - x1);
      const headLen = Math.max(10, sw * 4.2);
      const headAngle = Math.PI / 7;

      const shaftEndX = x2 - Math.cos(angle) * (headLen * 0.65);
      const shaftEndY = y2 - Math.sin(angle) * (headLen * 0.65);

      ctx.strokeStyle = annotation.color;
      ctx.fillStyle = annotation.color;
      ctx.lineWidth = sw;
      ctx.lineCap = "round";
      ctx.lineJoin = "round";

      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(shaftEndX, shaftEndY);
      ctx.stroke();

      ctx.beginPath();
      ctx.moveTo(x2, y2);
      ctx.lineTo(
        x2 - headLen * Math.cos(angle - headAngle),
        y2 - headLen * Math.sin(angle - headAngle)
      );
      ctx.lineTo(
        x2 - headLen * Math.cos(angle + headAngle),
        y2 - headLen * Math.sin(angle + headAngle)
      );
      ctx.closePath();
      ctx.fill();

      if (isSelected) {
        drawHandleDot(ctx, { x: x1, y: y1 });
        drawHandleDot(ctx, { x: x2, y: y2 });
      }
      break;
    }
    case "stepMarker": {
      const cx = annotation.center.x * sx;
      const cy = annotation.center.y * sy;
      const r = Math.max(8, annotation.radius * strokeScale);

      ctx.fillStyle = annotation.color;
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.fill();

      ctx.strokeStyle = "#ffffff";
      ctx.lineWidth = Math.max(1.5, r * 0.14);
      ctx.stroke();

      ctx.fillStyle = annotation.textColor;
      ctx.font = `700 ${Math.round(r * 1.05)}px system-ui, -apple-system, sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(String(annotation.step), cx, cy + 0.5);

      if (isSelected) {
        ctx.strokeStyle = "#1a73e8";
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(cx, cy, r + 4, 0, Math.PI * 2);
        ctx.stroke();
      }
      break;
    }
  }

  ctx.restore();
}

export function renderAnnotations(
  ctx: CanvasRenderingContext2D,
  annotations: readonly VectorAnnotation[],
  options: RenderAnnotationOptions = {}
): void {
  for (const annotation of annotations) {
    renderAnnotation(ctx, annotation, options);
  }
}

export function drawBurnInToContext(
  ctx: CanvasRenderingContext2D,
  source: CanvasImageSource,
  width: number,
  height: number,
  annotations: readonly VectorAnnotation[],
  options: { scaleX?: number; scaleY?: number } = {}
): void {
  ctx.save();
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = "source-over";
  ctx.clearRect(0, 0, width, height);
  ctx.drawImage(source, 0, 0, width, height);
  renderAnnotations(ctx, annotations, {
    showSelectionHandles: false,
    scaleX: options.scaleX ?? 1,
    scaleY: options.scaleY ?? 1,
  });
  ctx.restore();
}

export function burnInAnnotationsToCanvas(
  source: CanvasImageSource,
  width: number,
  height: number,
  annotations: readonly VectorAnnotation[],
  options: { scaleX?: number; scaleY?: number } = {}
): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(width));
  canvas.height = Math.max(1, Math.round(height));
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Failed to acquire 2D context for burn-in canvas");
  drawBurnInToContext(ctx, source, canvas.width, canvas.height, annotations, options);
  return canvas;
}

/**
 * Pure pixel-buffer overwrite for opaque masks. Guarantees every pixel inside
 * each mask rectangle is replaced by the mask RGB with alpha = 255.
 */
export function stripOpaqueMaskUnderneathPixels(
  imageData: { width: number; height: number; data: Uint8ClampedArray },
  masks: readonly OpaqueMaskAnnotation[],
  scaleX = 1,
  scaleY = 1
): void {
  const { width, height, data } = imageData;
  for (const mask of masks) {
    const r = normalizeRect(mask);
    const x0 = Math.max(0, Math.floor(r.x * scaleX));
    const y0 = Math.max(0, Math.floor(r.y * scaleY));
    const x1 = Math.min(width, Math.ceil((r.x + r.width) * scaleX));
    const y1 = Math.min(height, Math.ceil((r.y + r.height) * scaleY));
    const [red, green, blue] = parseOpaqueRgb(mask.fillColor);
    for (let y = y0; y < y1; y++) {
      for (let x = x0; x < x1; x++) {
        const idx = (y * width + x) * 4;
        data[idx] = red;
        data[idx + 1] = green;
        data[idx + 2] = blue;
        data[idx + 3] = 255;
      }
    }
  }
}

function loadImageElement(dataUrl: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("Failed to load source image for burn-in"));
    img.src = dataUrl;
  });
}

export async function composeBurnedInDataUrl(
  sourceDataUrl: string,
  annotations: readonly VectorAnnotation[],
  options: CompositeOptions = {}
): Promise<string> {
  const img = await loadImageElement(sourceDataUrl);
  const w = Math.max(1, img.naturalWidth || img.width);
  const h = Math.max(1, img.naturalHeight || img.height);
  const canvas = burnInAnnotationsToCanvas(img, w, h, annotations, {
    scaleX: options.scaleX ?? 1,
    scaleY: options.scaleY ?? 1,
  });

  // Perform explicit pixel overwrite pass for opaque masks as a defense-in-depth guarantee.
  const masks = annotations.filter((a): a is OpaqueMaskAnnotation => a.kind === "opaqueMask");
  if (masks.length > 0) {
    const ctx = canvas.getContext("2d");
    if (ctx) {
      const imageData = ctx.getImageData(0, 0, w, h);
      stripOpaqueMaskUnderneathPixels(
        imageData,
        masks,
        options.scaleX ?? 1,
        options.scaleY ?? 1
      );
      ctx.putImageData(imageData, 0, 0);
    }
  }

  const format = options.format ?? "image/png";
  return canvas.toDataURL(format, options.quality);
}
