// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { describe, expect, it } from "vitest";
import { align, anchor, bounds, inside, nearEdge, resize, snap, spread, targets } from "./geometry";
import { parseLength, parseNumber, show, size, ticks } from "./units";

const box = { id: "a", x: 10, y: 20, w: 40, h: 20, rot: 0 };
const near = (a: readonly number[], b: readonly number[]) => a.forEach((v, i) => void expect(v).toBeCloseTo(b[i] ?? Number.NaN, 6));

describe("units", () => {
  it("reads lengths the way people type them", () => {
    expect(parseLength("12", "mm")).toBe(12);
    expect(parseLength("1/2 in", "mm")).toBeCloseTo(12.7);
    expect(parseLength("1 1/2", "in")).toBeCloseTo(38.1);
    expect(parseLength("2,5 cm", "in")).toBe(25);
    expect(parseLength("10+5*2", "mm")).toBe(20);
    expect(parseLength("-3", "mm")).toBe(-3);
    for (const bad of ["", "abc", "1/0", "5 5", "--2", "alert(1)"]) expect(parseLength(bad, "mm")).toBeNull();
    expect(parseNumber("8-3-1")).toBe(4);
  });
  it("shows them back", () => {
    expect(show(12.7, "in")).toBe("0.5");
    expect(show(10, "mm")).toBe("10");
    expect(show(-0.001, "mm")).toBe("0");
    expect(size(101.6, 152.4, "in")).toBe("4 × 6 in");
    expect(size(66.67, 25.4, "mm")).toBe("66.7 × 25.4 mm");
  });
  it("keeps ruler ticks apart", () => {
    for (const z of [0.5, 2, 6, 20])
      for (const u of ["mm", "in"] as const) {
        const t = ticks(z, u);
        expect(t.minor * z).toBeGreaterThanOrEqual(5);
        expect(t.major).toBeGreaterThan(t.minor);
      }
  });
});

describe("geometry", () => {
  it("keeps the opposite corner still, at any angle", () => {
    for (const rot of [0, 30, 90, 200]) {
      const o = { ...box, rot };
      const n = resize(o, [1, 1], [5, 3], false);
      near(anchor(n, [-1, -1]), anchor(o, [-1, -1]));
      const e = resize(o, [-1, 0], [-4, 1], true);
      near(anchor(e, [1, 0]), anchor(o, [1, 0]));
      expect(e.w / e.h).toBeCloseTo(2);
    }
    expect(resize(box, [1, 0], [-500, 0], false).w).toBe(0.5);
  });
  it("measures turned boxes", () => {
    near(bounds({ ...box, rot: 90 }), [20, 10, 20, 40]);
    expect(inside({ ...box, rot: 90 }, [30, 12])).toBe(true);
    expect(inside(box, [30, 12])).toBe(false);
    expect(nearEdge(box, [11, 21], 2)).toBe(true);
    expect(nearEdge(box, [30, 30], 2)).toBe(false);
  });
  it("snaps to objects first, then to the grid", () => {
    const to = targets(100, 50, [[60, 5, 20, 10]], 2);
    const s = snap([19.4, 11, 40, 20], to, 1, 1);
    expect(s.d[0]).toBeCloseTo(0.6);
    expect(s.guides.x).toEqual([60]);
    expect(snap([11.3, 11.3, 5, 5], to, 0.2, 1).d[0]).toBeCloseTo(-0.3);
    expect(snap([11.3, 11.3, 5, 5], to, 0.2, 0).d).toEqual([0, 0]);
    expect(snap([10, 10, 89.5, 5], to, 1, 0, [1, 0]).d).toEqual([0.5, 0]);
  });
  it("lines objects up", () => {
    const b = { id: "b", x: 70, y: 0, w: 10, h: 10, rot: 0 };
    expect(align([box, b], "right", [100, 50]).get("a")).toEqual([30, 0]);
    expect(align([box], "center", [100, 50]).get("a")).toEqual([20, 0]);
    const c = { ...b, id: "c", x: 90 };
    expect(spread([box, b, c], false).get("b")).toEqual([-5, 0]);
    expect(spread([box, b], false).size).toBe(0);
  });
});
