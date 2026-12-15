import { describe, expect, it } from "vitest";
import {
  createArrowAnnotation,
  createOpaqueMaskAnnotation,
  createRectAnnotation,
  createStepMarkerAnnotation,
  hitTestAnnotations,
  moveAnnotation,
  nextStepNumber,
} from "./annotations.ts";

describe("annotations", () => {
  it("creates arrow, rect, opaqueMask, and stepMarker annotations", () => {
    const arrow = createArrowAnnotation({ x: 10, y: 20 }, { x: 110, y: 20 }, { id: "a1" });
    expect(arrow).toEqual({
      id: "a1",
      kind: "arrow",
      start: { x: 10, y: 20 },
      end: { x: 110, y: 20 },
      color: "#e53935",
      strokeWidth: 3,
    });

    const rect = createRectAnnotation(
      { x: 100, y: 80, width: -40, height: -30 },
      { id: "r1", fillColor: "rgba(255, 0, 0, 0.2)" }
    );
    expect(rect).toEqual({
      id: "r1",
      kind: "rect",
      x: 60,
      y: 50,
      width: 40,
      height: 30,
      color: "#e53935",
      strokeWidth: 3,
      fillColor: "rgba(255, 0, 0, 0.2)",
    });

    const maskHex = createOpaqueMaskAnnotation(
      { x: 20, y: 30, width: 80, height: 24 },
      { id: "m1", fillColor: "#11223380", label: "email" }
    );
    expect(maskHex.fillColor).toBe("#112233");
    expect(maskHex.label).toBe("email");

    const maskTransparent = createOpaqueMaskAnnotation(
      { x: 0, y: 0, width: 10, height: 10 },
      { id: "m2", fillColor: "transparent" }
    );
    expect(maskTransparent.fillColor).toBe("#000000");

    const step1 = createStepMarkerAnnotation({ x: 50, y: 60 }, 1, { id: "s1" });
    expect(step1.step).toBe(1);
    expect(nextStepNumber([arrow, step1])).toBe(2);
  });

  it("hit-tests handles, bodies, and stacking order", () => {
    const arrow = createArrowAnnotation({ x: 10, y: 10 }, { x: 110, y: 10 }, { id: "a1" });
    const hollowRect = createRectAnnotation(
      { x: 200, y: 50, width: 100, height: 80 },
      { id: "r1" }
    );
    const mask = createOpaqueMaskAnnotation(
      { x: 400, y: 50, width: 80, height: 40 },
      { id: "m1" }
    );
    const step = createStepMarkerAnnotation({ x: 250, y: 90 }, 1, { id: "s1", radius: 14 });

    const list = [arrow, hollowRect, mask, step];

    expect(hitTestAnnotations(list, { x: 11, y: 11 })).toEqual({ id: "a1", handle: "start" });
    expect(hitTestAnnotations(list, { x: 109, y: 11 })).toEqual({ id: "a1", handle: "end" });
    expect(hitTestAnnotations(list, { x: 60, y: 12 })).toEqual({ id: "a1", handle: "body" });

    expect(hitTestAnnotations(list, { x: 200, y: 50 })).toEqual({ id: "r1", handle: "nw" });
    expect(hitTestAnnotations(list, { x: 300, y: 130 })).toEqual({ id: "r1", handle: "se" });
    expect(hitTestAnnotations(list, { x: 250, y: 50 })).toEqual({ id: "r1", handle: "body" });
    // Center of hollowRect is occupied by stepMarker (which is on top).
    expect(hitTestAnnotations(list, { x: 250, y: 90 })).toEqual({ id: "s1", handle: "body" });
    // Inside hollowRect away from edges and stepMarker should miss.
    expect(hitTestAnnotations(list, { x: 225, y: 105 })).toBeNull();

    // OpaqueMask is solid so interior hits body.
    expect(hitTestAnnotations(list, { x: 440, y: 70 })).toEqual({ id: "m1", handle: "body" });
  });

  it("moves annotations and clamps them to viewport bounds", () => {
    const bounds = { width: 300, height: 200 };

    const arrow = createArrowAnnotation({ x: 20, y: 20 }, { x: 80, y: 40 }, { id: "a1" });
    const movedArrow = moveAnnotation(arrow, 500, -50, bounds);
    expect(movedArrow).toMatchObject({
      start: { x: 240, y: 0 },
      end: { x: 300, y: 20 },
    });

    const mask = createOpaqueMaskAnnotation({ x: 10, y: 10, width: 60, height: 30 }, { id: "m1" });
    const movedMask = moveAnnotation(mask, 280, 190, bounds);
    expect(movedMask).toMatchObject({ x: 240, y: 170, width: 60, height: 30 });

    const step = createStepMarkerAnnotation({ x: 50, y: 50 }, 1, { id: "s1", radius: 15 });
    const movedStep = moveAnnotation(step, -100, 300, bounds);
    expect(movedStep).toMatchObject({ center: { x: 15, y: 185 } });
  });
});
