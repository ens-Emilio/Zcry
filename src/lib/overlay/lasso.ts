// Port of reference/CTS/Capture/LassoPathSampler.cs + LassoBoundsCalculator.cs (geometry only).
// Samples pointer positions during a lasso drag and produces the closed path
// plus its bounding box.

export interface Point {
  x: number;
  y: number;
}

export class LassoPath {
  #points: Point[] = [];
  #minDistanceSq: number;

  constructor(minDistancePx = 2) {
    this.#minDistanceSq = minDistancePx * minDistancePx;
  }

  get points(): readonly Point[] {
    return this.#points;
  }

  get isEmpty(): boolean {
    return this.#points.length === 0;
  }

  add(p: Point): void {
    const last = this.#points[this.#points.length - 1];
    if (last) {
      const dx = p.x - last.x;
      const dy = p.y - last.y;
      // Skip jitter below the sampling distance.
      if (dx * dx + dy * dy < this.#minDistanceSq) return;
    }
    this.#points.push(p);
  }

  bounds(): { x: number; y: number; width: number; height: number } | null {
    if (this.#points.length === 0) return null;
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const p of this.#points) {
      if (p.x < minX) minX = p.x;
      if (p.y < minY) minY = p.y;
      if (p.x > maxX) maxX = p.x;
      if (p.y > maxY) maxY = p.y;
    }
    return { x: minX, y: minY, width: maxX - minX, height: maxY - minY };
  }

  // Point-in-polygon hit test (ray casting) - used to crop the screenshot to
  // the circled region, matching CircleFlow's crop behavior.
  contains(p: Point): boolean {
    const pts = this.#points;
    let inside = false;
    for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
      const a = pts[j]!;
      const b = pts[i]!;
      const intersects =
        a.y > p.y !== b.y > p.y &&
        p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x;
      if (intersects) inside = !inside;
    }
    return inside;
  }

  drawTo(ctx: CanvasRenderingContext2D): void {
    drawSmoothLassoPath(ctx, this.#points, true);
    if (this.#points.length >= 2) ctx.stroke();
  }
}

export function createFullScreenSelection(
  width: number,
  height: number
): { bounds: { x: number; y: number; width: number; height: number }; path: Point[] } {
  const w = Math.max(1, Math.round(width));
  const h = Math.max(1, Math.round(height));
  return {
    bounds: { x: 0, y: 0, width: w, height: h },
    path: [
      { x: 0, y: 0 },
      { x: w, y: 0 },
      { x: w, y: h },
      { x: 0, y: h },
    ],
  };
}

export function appendSampledPoint(pts: Point[], next: Point, minDistancePx = 2): boolean {
  const last = pts[pts.length - 1];
  if (last) {
    const dx = next.x - last.x;
    const dy = next.y - last.y;
    if (dx * dx + dy * dy < minDistancePx * minDistancePx) return false;
  }
  pts.push(next);
  return true;
}

export function drawSmoothLassoPath(
  ctx: CanvasRenderingContext2D,
  pts: readonly Point[],
  closePath = true
): void {
  if (pts.length < 2) return;
  ctx.beginPath();
  ctx.moveTo(pts[0]!.x, pts[0]!.y);
  if (pts.length === 2) {
    ctx.lineTo(pts[1]!.x, pts[1]!.y);
  } else {
    for (let i = 1; i < pts.length - 1; i++) {
      const curr = pts[i]!;
      const next = pts[i + 1]!;
      const midX = (curr.x + next.x) / 2;
      const midY = (curr.y + next.y) / 2;
      ctx.quadraticCurveTo(curr.x, curr.y, midX, midY);
    }
    const last = pts[pts.length - 1]!;
    ctx.lineTo(last.x, last.y);
  }
  if (closePath) ctx.closePath();
}

export function drawPenStroke(ctx: CanvasRenderingContext2D, pts: readonly Point[]): void {
  if (pts.length < 2) return;
  ctx.save();
  ctx.lineCap = "round";
  ctx.lineJoin = "round";

  drawSmoothLassoPath(ctx, pts, false);
  ctx.strokeStyle = "#ffffff";
  ctx.lineWidth = 7;
  ctx.stroke();

  drawSmoothLassoPath(ctx, pts, false);
  ctx.strokeStyle = "#e53935";
  ctx.lineWidth = 4;
  ctx.stroke();
  ctx.restore();
}

export interface SelectionRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type AspectRatioLock = "free" | "1:1" | "4:3" | "16:9";

export type RectHandle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "move";

export interface ViewportBounds {
  width: number;
  height: number;
}

export type NudgeDirection = "left" | "right" | "up" | "down";

export interface RectAdjustOptions {
  lock?: AspectRatioLock;
  viewport?: ViewportBounds;
  minSize?: number;
}

export interface NudgeRectOptions extends RectAdjustOptions {
  stepPx?: number;
  mode?: "move" | "resize";
  edge?: "end" | "start";
}

export function aspectRatioValue(lock: AspectRatioLock): number | null {
  switch (lock) {
    case "1:1":
      return 1;
    case "4:3":
      return 4 / 3;
    case "16:9":
      return 16 / 9;
    default:
      return null;
  }
}

export function normalizeRect(rect: SelectionRect): SelectionRect {
  const x = rect.width >= 0 ? rect.x : rect.x + rect.width;
  const y = rect.height >= 0 ? rect.y : rect.y + rect.height;
  return {
    x,
    y,
    width: Math.abs(rect.width),
    height: Math.abs(rect.height),
  };
}

export function rectToPolygon(rect: SelectionRect): Point[] {
  const r = normalizeRect(rect);
  return [
    { x: r.x, y: r.y },
    { x: r.x + r.width, y: r.y },
    { x: r.x + r.width, y: r.y + r.height },
    { x: r.x, y: r.y + r.height },
  ];
}

export function clampRect(
  rect: SelectionRect,
  viewport: ViewportBounds,
  minSize = 1
): SelectionRect {
  const r = normalizeRect(rect);
  const maxW = Math.max(1, viewport.width);
  const maxH = Math.max(1, viewport.height);
  const effectiveMinW = Math.min(Math.max(1, minSize), maxW);
  const effectiveMinH = Math.min(Math.max(1, minSize), maxH);
  const width = Math.min(Math.max(r.width, effectiveMinW), maxW);
  const height = Math.min(Math.max(r.height, effectiveMinH), maxH);
  const x = Math.min(Math.max(0, r.x), maxW - width);
  const y = Math.min(Math.max(0, r.y), maxH - height);
  return { x, y, width, height };
}

export function rectFromDragCorners(
  anchor: Point,
  current: Point,
  lock: AspectRatioLock = "free",
  viewport?: ViewportBounds
): SelectionRect {
  const clampedAnchor = viewport
    ? {
        x: Math.min(Math.max(0, anchor.x), viewport.width),
        y: Math.min(Math.max(0, anchor.y), viewport.height),
      }
    : anchor;
  const dx = current.x - clampedAnchor.x;
  const dy = current.y - clampedAnchor.y;
  const sx = dx >= 0 ? 1 : -1;
  const sy = dy >= 0 ? 1 : -1;
  let w = Math.abs(dx);
  let h = Math.abs(dy);

  const ratio = aspectRatioValue(lock);
  if (ratio !== null) {
    if (w / ratio >= h) {
      h = w / ratio;
    } else {
      w = h * ratio;
    }
  }

  if (viewport) {
    const maxW = sx > 0 ? Math.max(0, viewport.width - clampedAnchor.x) : Math.max(0, clampedAnchor.x);
    const maxH = sy > 0 ? Math.max(0, viewport.height - clampedAnchor.y) : Math.max(0, clampedAnchor.y);
    if (ratio !== null) {
      const scale = Math.min(1, w > 0 ? maxW / w : 1, h > 0 ? maxH / h : 1);
      w *= scale;
      h *= scale;
    } else {
      w = Math.min(w, maxW);
      h = Math.min(h, maxH);
    }
  }

  return {
    x: sx > 0 ? clampedAnchor.x : clampedAnchor.x - w,
    y: sy > 0 ? clampedAnchor.y : clampedAnchor.y - h,
    width: w,
    height: h,
  };
}

export function pointInRect(rect: SelectionRect, point: Point, padding = 0): boolean {
  const r = normalizeRect(rect);
  return (
    point.x >= r.x - padding &&
    point.x <= r.x + r.width + padding &&
    point.y >= r.y - padding &&
    point.y <= r.y + r.height + padding
  );
}

export function getRectHandles(rect: SelectionRect): Record<Exclude<RectHandle, "move">, Point> {
  const r = normalizeRect(rect);
  const cx = r.x + r.width / 2;
  const cy = r.y + r.height / 2;
  const right = r.x + r.width;
  const bottom = r.y + r.height;
  return {
    nw: { x: r.x, y: r.y },
    n: { x: cx, y: r.y },
    ne: { x: right, y: r.y },
    e: { x: right, y: cy },
    se: { x: right, y: bottom },
    s: { x: cx, y: bottom },
    sw: { x: r.x, y: bottom },
    w: { x: r.x, y: cy },
  };
}

const HANDLE_HIT_ORDER: readonly Exclude<RectHandle, "move">[] = [
  "nw",
  "ne",
  "se",
  "sw",
  "n",
  "e",
  "s",
  "w",
];

export function hitTestRectHandle(
  rect: SelectionRect,
  point: Point,
  hitRadius = 10
): RectHandle | null {
  const handles = getRectHandles(rect);
  const radiusSq = hitRadius * hitRadius;
  let bestHandle: Exclude<RectHandle, "move"> | null = null;
  let bestDistSq = radiusSq;

  for (const key of HANDLE_HIT_ORDER) {
    const h = handles[key];
    const dx = point.x - h.x;
    const dy = point.y - h.y;
    const distSq = dx * dx + dy * dy;
    if (distSq <= bestDistSq) {
      bestDistSq = distSq;
      bestHandle = key;
    }
  }

  if (bestHandle) return bestHandle;
  return pointInRect(rect, point) ? "move" : null;
}

function applyAspectRatioToBounds(
  left: number,
  top: number,
  right: number,
  bottom: number,
  handle: Exclude<RectHandle, "move">,
  ratio: number,
  minSize: number,
  viewport?: ViewportBounds
): SelectionRect {
  let w = Math.max(minSize, right - left);
  let h = Math.max(minSize, bottom - top);
  const minW = ratio >= 1 ? minSize * ratio : minSize;
  const minH = ratio >= 1 ? minSize : minSize / ratio;

  if (handle === "e" || handle === "w") {
    w = Math.max(minW, w);
    h = w / ratio;
    const cy = (top + bottom) / 2;
    let x = handle === "w" ? right - w : left;
    let y = cy - h / 2;
    if (viewport) {
      const maxW = handle === "w" ? right : viewport.width - left;
      const maxH = viewport.height;
      const scale = Math.min(1, maxW / w, maxH / h);
      w *= scale;
      h *= scale;
      x = handle === "w" ? right - w : left;
      y = Math.min(Math.max(0, cy - h / 2), Math.max(0, viewport.height - h));
    }
    return { x, y, width: w, height: h };
  }

  if (handle === "n" || handle === "s") {
    h = Math.max(minH, h);
    w = h * ratio;
    const cx = (left + right) / 2;
    let y = handle === "n" ? bottom - h : top;
    let x = cx - w / 2;
    if (viewport) {
      const maxH = handle === "n" ? bottom : viewport.height - top;
      const maxW = viewport.width;
      const scale = Math.min(1, maxW / w, maxH / h);
      w *= scale;
      h *= scale;
      y = handle === "n" ? bottom - h : top;
      x = Math.min(Math.max(0, cx - w / 2), Math.max(0, viewport.width - w));
    }
    return { x, y, width: w, height: h };
  }

  // Corner handle: keep opposite corner fixed.
  const anchorX = handle.includes("w") ? right : left;
  const anchorY = handle.includes("n") ? bottom : top;
  if (w / ratio >= h) {
    w = Math.max(minW, w);
    h = w / ratio;
  } else {
    h = Math.max(minH, h);
    w = h * ratio;
  }

  if (viewport) {
    const maxW = handle.includes("w") ? anchorX : Math.max(0, viewport.width - anchorX);
    const maxH = handle.includes("n") ? anchorY : Math.max(0, viewport.height - anchorY);
    const scale = Math.min(1, w > 0 ? maxW / w : 1, h > 0 ? maxH / h : 1);
    w *= scale;
    h *= scale;
  }

  return {
    x: handle.includes("w") ? anchorX - w : anchorX,
    y: handle.includes("n") ? anchorY - h : anchorY,
    width: w,
    height: h,
  };
}

export function resizeRectByHandle(
  rect: SelectionRect,
  handle: RectHandle,
  delta: Point,
  options: RectAdjustOptions = {}
): SelectionRect {
  const minSize = Math.max(1, options.minSize ?? 8);
  const r = normalizeRect(rect);

  if (handle === "move") {
    const moved: SelectionRect = {
      x: r.x + delta.x,
      y: r.y + delta.y,
      width: r.width,
      height: r.height,
    };
    return options.viewport ? clampRect(moved, options.viewport, minSize) : moved;
  }

  let left = r.x;
  let top = r.y;
  let right = r.x + r.width;
  let bottom = r.y + r.height;

  if (handle.includes("w")) {
    left = Math.min(right - minSize, left + delta.x);
  }
  if (handle.includes("e")) {
    right = Math.max(left + minSize, right + delta.x);
  }
  if (handle.includes("n")) {
    top = Math.min(bottom - minSize, top + delta.y);
  }
  if (handle.includes("s")) {
    bottom = Math.max(top + minSize, bottom + delta.y);
  }

  if (options.viewport) {
    left = Math.max(0, left);
    top = Math.max(0, top);
    right = Math.min(options.viewport.width, right);
    bottom = Math.min(options.viewport.height, bottom);
    if (right - left < minSize) {
      if (handle.includes("w")) left = Math.max(0, right - minSize);
      else right = Math.min(options.viewport.width, left + minSize);
    }
    if (bottom - top < minSize) {
      if (handle.includes("n")) top = Math.max(0, bottom - minSize);
      else bottom = Math.min(options.viewport.height, top + minSize);
    }
  }

  const ratio = aspectRatioValue(options.lock ?? "free");
  if (ratio !== null) {
    return applyAspectRatioToBounds(left, top, right, bottom, handle, ratio, minSize, options.viewport);
  }

  return {
    x: left,
    y: top,
    width: Math.max(minSize, right - left),
    height: Math.max(minSize, bottom - top),
  };
}

export function nudgeRect(
  rect: SelectionRect,
  direction: NudgeDirection,
  options: NudgeRectOptions = {}
): SelectionRect {
  const step = options.stepPx ?? 1;
  const mode = options.mode ?? "move";

  if (mode === "move") {
    const dx = direction === "left" ? -step : direction === "right" ? step : 0;
    const dy = direction === "up" ? -step : direction === "down" ? step : 0;
    return resizeRectByHandle(rect, "move", { x: dx, y: dy }, options);
  }

  const edge = options.edge ?? "end";
  let handle: RectHandle;
  let delta: Point;

  if (edge === "end") {
    switch (direction) {
      case "right":
        handle = "e";
        delta = { x: step, y: 0 };
        break;
      case "left":
        handle = "e";
        delta = { x: -step, y: 0 };
        break;
      case "down":
        handle = "s";
        delta = { x: 0, y: step };
        break;
      case "up":
        handle = "s";
        delta = { x: 0, y: -step };
        break;
    }
  } else {
    switch (direction) {
      case "left":
        handle = "w";
        delta = { x: -step, y: 0 };
        break;
      case "right":
        handle = "w";
        delta = { x: step, y: 0 };
        break;
      case "up":
        handle = "n";
        delta = { x: 0, y: -step };
        break;
      case "down":
        handle = "n";
        delta = { x: 0, y: step };
        break;
    }
  }

  return resizeRectByHandle(rect, handle, delta, options);
}

export function drawSelectionRect(
  ctx: CanvasRenderingContext2D,
  rect: SelectionRect,
  options: {
    strokeColor?: string;
    fillColor?: string;
    lineWidth?: number;
    handleSize?: number;
    showHandles?: boolean;
  } = {}
): void {
  const r = normalizeRect(rect);
  const strokeColor = options.strokeColor ?? "#4285f4";
  const fillColor = options.fillColor ?? "rgba(66, 133, 244, 0.12)";
  const lineWidth = options.lineWidth ?? 2;
  const handleSize = options.handleSize ?? 8;

  ctx.save();
  ctx.fillStyle = fillColor;
  ctx.fillRect(r.x, r.y, r.width, r.height);

  ctx.strokeStyle = strokeColor;
  ctx.lineWidth = lineWidth;
  ctx.strokeRect(r.x, r.y, r.width, r.height);

  if (options.showHandles !== false) {
    const handles = getRectHandles(r);
    const half = handleSize / 2;
    ctx.fillStyle = "#ffffff";
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = 1.5;
    for (const pt of Object.values(handles)) {
      ctx.fillRect(pt.x - half, pt.y - half, handleSize, handleSize);
      ctx.strokeRect(pt.x - half, pt.y - half, handleSize, handleSize);
    }
  }
  ctx.restore();
}
