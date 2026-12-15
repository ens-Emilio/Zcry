import { describe, expect, it } from "vitest";
import {
  nudgeRect,
  rectFromDragCorners,
  resizeRectByHandle,
} from "./lasso.ts";

describe("lasso rect geometry", () => {
  it("computes rectFromDragCorners with 1:1, 4:3, and 16:9 aspect locks", () => {
    const square = rectFromDragCorners({ x: 100, y: 100 }, { x: 220, y: 160 }, "1:1");
    expect(square).toEqual({ x: 100, y: 100, width: 120, height: 120 });

    const fourByThree = rectFromDragCorners({ x: 50, y: 50 }, { x: 210, y: 110 }, "4:3");
    expect(fourByThree.x).toBe(50);
    expect(fourByThree.y).toBe(50);
    expect(fourByThree.width).toBeCloseTo(160);
    expect(fourByThree.height).toBeCloseTo(120);

    const sixteenByNine = rectFromDragCorners({ x: 300, y: 300 }, { x: 140, y: 210 }, "16:9");
    expect(sixteenByNine.width).toBeCloseTo(160);
    expect(sixteenByNine.height).toBeCloseTo(90);
    expect(sixteenByNine.x).toBeCloseTo(140);
    expect(sixteenByNine.y).toBeCloseTo(210);
  });

  it("clamps locked rectFromDragCorners inside viewport bounds", () => {
    const clamped = rectFromDragCorners(
      { x: 100, y: 100 },
      { x: 500, y: 300 },
      "16:9",
      { width: 260, height: 200 }
    );
    expect(clamped.x).toBe(100);
    expect(clamped.y).toBe(100);
    expect(clamped.width).toBeCloseTo(160);
    expect(clamped.height).toBeCloseTo(90);
  });

  it("resizes rect by handles with and without aspect lock", () => {
    const base = { x: 100, y: 100, width: 160, height: 120 };

    expect(resizeRectByHandle(base, "move", { x: 25, y: -30 })).toEqual({
      x: 125,
      y: 70,
      width: 160,
      height: 120,
    });

    const movedClamped = resizeRectByHandle(
      base,
      "move",
      { x: 200, y: 200 },
      { viewport: { width: 300, height: 250 } }
    );
    expect(movedClamped).toEqual({ x: 140, y: 130, width: 160, height: 120 });

    const resizedCorner = resizeRectByHandle(
      base,
      "se",
      { x: 160, y: 0 },
      { lock: "16:9" }
    );
    expect(resizedCorner.x).toBe(100);
    expect(resizedCorner.y).toBe(100);
    expect(resizedCorner.width).toBeCloseTo(320);
    expect(resizedCorner.height).toBeCloseTo(180);

    const resizedNw = resizeRectByHandle(
      base,
      "nw",
      { x: -40, y: 0 },
      { lock: "1:1" }
    );
    expect(resizedNw.width).toBeCloseTo(200);
    expect(resizedNw.height).toBeCloseTo(200);
    expect(resizedNw.x).toBeCloseTo(60);
    expect(resizedNw.y).toBeCloseTo(20);
  });

  it("nudges rect in move and resize modes while respecting viewport bounds", () => {
    const base = { x: 10, y: 20, width: 100, height: 80 };
    const viewport = { width: 200, height: 150 };

    expect(nudgeRect(base, "right", { stepPx: 15, viewport })).toEqual({
      x: 25,
      y: 20,
      width: 100,
      height: 80,
    });
    expect(nudgeRect(base, "left", { stepPx: 50, viewport })).toEqual({
      x: 0,
      y: 20,
      width: 100,
      height: 80,
    });

    expect(
      nudgeRect(base, "right", { mode: "resize", edge: "end", stepPx: 20, viewport })
    ).toEqual({
      x: 10,
      y: 20,
      width: 120,
      height: 80,
    });

    expect(
      nudgeRect(base, "left", { mode: "resize", edge: "start", stepPx: 5, viewport })
    ).toEqual({
      x: 5,
      y: 20,
      width: 105,
      height: 80,
    });
  });
});
