// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { Box } from "./ipc";

export interface Place {
  x: number;
  y: number;
  w: number;
  h: number;
  rot: number;
}
export type Pt = [number, number];
export type Handle = readonly [-1 | 0 | 1, -1 | 0 | 1];
export const HANDLES: Handle[] = [
  [-1, -1],
  [0, -1],
  [1, -1],
  [1, 0],
  [1, 1],
  [0, 1],
  [-1, 1],
  [-1, 0],
];
const rad = (d: number) => (d * Math.PI) / 180;
export function turn([x, y]: Pt, deg: number): Pt {
  const [c, s] = [Math.cos(rad(deg)), Math.sin(rad(deg))];
  return [x * c - y * s, x * s + y * c];
}
export const middle = (o: Place): Pt => [o.x + o.w / 2, o.y + o.h / 2];
/** A corner or side of a turned box: -1, 0 or 1 across and down. */
export function anchor(o: Place, h: Handle): Pt {
  const [cx, cy] = middle(o);
  const [dx, dy] = turn([(h[0] * o.w) / 2, (h[1] * o.h) / 2], o.rot);
  return [cx + dx, cy + dy];
}
export function bounds(o: Place): Box {
  if (!o.rot) return [o.x, o.y, o.w, o.h];
  const p = (
    [
      [-1, -1],
      [1, -1],
      [1, 1],
      [-1, 1],
    ] as Handle[]
  ).map((h) => anchor(o, h));
  const [xs, ys] = [p.map((q) => q[0]), p.map((q) => q[1])];
  const [x, y] = [Math.min(...xs), Math.min(...ys)];
  return [x, y, Math.max(...xs) - x, Math.max(...ys) - y];
}
export function union(b: Box[]): Box {
  const x = Math.min(...b.map((r) => r[0]));
  const y = Math.min(...b.map((r) => r[1]));
  return [x, y, Math.max(...b.map((r) => r[0] + r[2])) - x, Math.max(...b.map((r) => r[1] + r[3])) - y];
}
export function inside(o: Place, p: Pt, slack = 0): boolean {
  const [cx, cy] = middle(o);
  const [x, y] = turn([p[0] - cx, p[1] - cy], -o.rot);
  return Math.abs(x) <= o.w / 2 + slack && Math.abs(y) <= o.h / 2 + slack;
}
/** Whether a point is close to the edge, for shapes one can see through. */
export function nearEdge(o: Place, p: Pt, slack: number): boolean {
  return inside(o, p, slack) && !inside({ ...o, x: o.x + slack, y: o.y + slack, w: o.w - 2 * slack, h: o.h - 2 * slack }, p);
}
const MIN = 0.5;
/** Pull one handle by a distance on the label. The opposite side stays where it is, also when turned. */
export function resize<T extends Place>(o: T, h: Handle, d: Pt, keep: boolean, min = MIN): T {
  const [dx, dy] = turn(d, -o.rot);
  let w = h[0] ? Math.max(min, o.w + h[0] * dx) : o.w;
  let t = h[1] ? Math.max(min, o.h + h[1] * dy) : o.h;
  if (keep && o.w > 0 && o.h > 0) {
    const k = !h[0] ? t / o.h : !h[1] ? w / o.w : Math.max(w / o.w, t / o.h);
    [w, t] = [o.w * k, o.h * k];
  }
  const [cx, cy] = middle(o);
  const [mx, my] = turn([(h[0] * (w - o.w)) / 2, (h[1] * (t - o.h)) / 2], o.rot);
  return { ...o, x: cx + mx - w / 2, y: cy + my - t / 2, w, h: t };
}
export interface Lines {
  x: number[];
  y: number[];
}
/** Lines worth snapping to: edges and middle of the label and of other objects. */
export function targets(w: number, h: number, others: Box[], margin: number): Lines {
  const x = [0, w / 2, w, margin, w - margin];
  const y = [0, h / 2, h, margin, h - margin];
  for (const [bx, by, bw, bh] of others) {
    x.push(bx, bx + bw / 2, bx + bw);
    y.push(by, by + bh / 2, by + bh);
  }
  return { x, y };
}
function pull(own: number[], to: number[], reach: number): { d: number; at: number[] } {
  let d = Number.POSITIVE_INFINITY;
  for (const a of own) for (const b of to) if (Math.abs(b - a) < Math.abs(d)) d = b - a;
  if (Math.abs(d) > reach) return { d: 0, at: [] };
  const at = to.filter((b) => own.some((a) => Math.abs(b - a - d) < 0.005));
  return { d, at: [...new Set(at)] };
}
export interface Snap {
  d: Pt;
  guides: Lines;
}
/** Move a box onto the nearest lines. Object lines win over the grid. */
export function snap(b: Box, to: Lines, reach: number, grid: number, edges: Handle | null = null): Snap {
  const xs = !edges ? [b[0], b[0] + b[2] / 2, b[0] + b[2]] : edges[0] < 0 ? [b[0]] : edges[0] > 0 ? [b[0] + b[2]] : [];
  const ys = !edges ? [b[1], b[1] + b[3] / 2, b[1] + b[3]] : edges[1] < 0 ? [b[1]] : edges[1] > 0 ? [b[1] + b[3]] : [];
  const px = pull(xs, to.x, reach);
  const py = pull(ys, to.y, reach);
  const toGrid = (v: number[]) => (grid > 0 && v[0] !== undefined ? Math.round(v[0] / grid) * grid - v[0] : 0);
  return { d: [px.at.length ? px.d : toGrid(xs), py.at.length ? py.d : toGrid(ys)], guides: { x: px.at, y: py.at } };
}
export type Side = "left" | "center" | "right" | "top" | "middle" | "bottom";
/** Line objects up with each other, or a single one with the label. */
export function align<T extends Place & { id: string }>(objs: T[], side: Side, label: Pt): Map<string, Pt> {
  const all = objs.map((o) => bounds(o));
  const to: Box = objs.length > 1 ? union(all) : [0, 0, label[0], label[1]];
  const out = new Map<string, Pt>();
  objs.forEach((o, i) => {
    const b = all[i] as Box;
    const d: Pt = [0, 0];
    if (side === "left") d[0] = to[0] - b[0];
    if (side === "center") d[0] = to[0] + to[2] / 2 - b[0] - b[2] / 2;
    if (side === "right") d[0] = to[0] + to[2] - b[0] - b[2];
    if (side === "top") d[1] = to[1] - b[1];
    if (side === "middle") d[1] = to[1] + to[3] / 2 - b[1] - b[3] / 2;
    if (side === "bottom") d[1] = to[1] + to[3] - b[1] - b[3];
    out.set(o.id, d);
  });
  return out;
}
/** Even gaps between three or more objects; the outer two stay. */
export function spread<T extends Place & { id: string }>(objs: T[], down: boolean): Map<string, Pt> {
  const k = down ? 1 : 0;
  const all = objs.map((o) => ({ id: o.id, b: bounds(o) })).sort((a, b) => a.b[k] - b.b[k]);
  const out = new Map<string, Pt>();
  const [first, last] = [all[0], all.at(-1)];
  if (!first || !last || all.length < 3) return out;
  const full = last.b[k] + last.b[k + 2]! - first.b[k];
  const gap = (full - all.reduce((s, a) => s + a.b[k + 2]!, 0)) / (all.length - 1);
  let at = first.b[k];
  for (const a of all) {
    out.set(a.id, down ? [0, at - a.b[k]] : [at - a.b[k], 0]);
    at += a.b[k + 2]! + gap;
  }
  return out;
}
/** Places on a sheet, in reading order, as in Rust. */
export function slots(cols: number, rows: number): Pt[] {
  return Array.from({ length: cols * rows }, (_, i) => [i % cols, Math.floor(i / cols)]);
}
