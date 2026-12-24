// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { create } from "zustand";
import { again } from "@/app/query";
import { fail, go, say, setting } from "@/app/store";
import type { Lines, Pt } from "@/lib/geometry";
import { type Design, ipc, type Kind, type Label, type Obj } from "@/lib/ipc";

interface Editor {
  design: Design | null;
  past: Design[];
  future: Design[];
  sel: string[];
  /** Text being typed on the label itself. */
  typing: string | null;
  /** The last finished drawing, and the design it shows. */
  label: Label | null;
  drawn: Design | null;
  /** Rows of the table, and which one is on the label. */
  ids: number[];
  columns: string[];
  at: number;
  /** Pixels per millimetre, or null to fit the window. */
  zoom: number | null;
  /** What it really is on screen. */
  scale: number;
  guides: Lines;
  state: "saved" | "waiting" | "saving" | "failed";
}
const empty: Editor = {
  design: null,
  past: [],
  future: [],
  sel: [],
  typing: null,
  label: null,
  drawn: null,
  ids: [],
  columns: [],
  at: 0,
  zoom: null,
  scale: 4,
  guides: { x: [], y: [] },
  state: "saved",
};
export const useEditor = create<Editor>(() => empty);
const put = useEditor.setState;
const now = useEditor.getState;

// ---- Drawing: one at a time, always ending with the newest design. ----
let busy = false;
let stale = false;
export async function draw() {
  if (busy) {
    stale = true;
    return;
  }
  busy = true;
  try {
    do {
      stale = false;
      const { design, ids, at } = now();
      if (!design) break;
      const id = ids[at];
      const [label] = await ipc.render({ design, ids: id === undefined ? [] : [id], first: at + 1, total: Math.max(1, ids.length) });
      if (label && now().design?.id === design.id) put({ label, drawn: design });
    } while (stale);
  } catch (e) {
    fail(e);
  } finally {
    busy = false;
  }
}

// ---- Saving: by itself, shortly after the last change. ----
let timer: ReturnType<typeof setTimeout> | undefined;
export async function save() {
  clearTimeout(timer);
  const { design, state } = now();
  if (!design || state === "saved") return;
  put({ state: "saving" });
  try {
    await ipc.saveDesign({ ...design, name: design.name.trim() || "Untitled label" });
    if (now().design === design) put({ state: "saved" });
    again("designs");
  } catch (e) {
    put({ state: "failed" });
    fail(e);
  }
}
const later = () => {
  put({ state: "waiting" });
  clearTimeout(timer);
  timer = setTimeout(save, 600);
};

// ---- Opening ----
export async function openDesign(d: Design, screen = true) {
  await save();
  put({ ...empty, design: d });
  setting("design", d.id);
  // The Records screen then shows the list this label is made from.
  if (d.table) setting("table", d.table);
  if (screen) go("design");
  await loadRows();
  draw();
}
export async function closeDesign() {
  await save();
  put(empty);
}
/** Bring row numbers up to date after the table changed elsewhere. */
export async function loadRows() {
  const { design, ids, at } = now();
  if (!design) return;
  if (!design.table) return put({ ids: [], columns: [], at: 0 });
  try {
    const tables = await ipc.tables();
    const t = tables.find((t) => t.id === design.table);
    const next = t ? await ipc.lineIds(t.id, "", null) : [];
    if (now().design?.id !== design.id) return;
    const same = next.indexOf(ids[at] ?? -1);
    put({ ids: next, columns: t?.columns ?? [], at: same >= 0 ? same : Math.min(at, Math.max(0, next.length - 1)) });
  } catch (e) {
    fail(e);
  }
}

// ---- Changing ----
let run = { key: "", at: 0 };
/** Change the design. Changes with the same `merge` key in quick succession undo together. */
export function change(f: (d: Design) => Design, merge = "") {
  const { design, past } = now();
  if (!design) return;
  const next = f(design);
  if (next === design) return;
  const t = Date.now();
  const joins = merge !== "" && merge === run.key && (merge === "drag" || t - run.at < 900) && past.length > 0;
  run = { key: merge, at: t };
  put({ design: next, past: joins ? past : [...past.slice(-149), design], future: [] });
  later();
  draw();
}
export const settle = () => {
  run = { key: "", at: 0 };
};
function jump(to: Design, past: Design[], future: Design[]) {
  const from = now().design;
  settle();
  put({ design: to, past, future, sel: now().sel.filter((i) => to.objects.some((o) => o.id === i)), typing: null });
  later();
  if (from?.table !== to.table) loadRows().then(draw);
  else draw();
}
export function undo() {
  const { design, past, future } = now();
  const to = past.at(-1);
  if (design && to) jump(to, past.slice(0, -1), [design, ...future]);
}
export function redo() {
  const { design, past, future } = now();
  const [to, ...rest] = future;
  if (design && to) jump(to, [...past, design], rest);
}

export const select = (sel: string[]) => put({ sel, typing: null });
export const chosen = (s: Pick<Editor, "design" | "sel">): Obj[] => s.design?.objects.filter((o) => s.sel.includes(o.id)) ?? [];
export const edit = (ids: string[], f: (o: Obj) => Obj, merge = "") =>
  change((d) => ({ ...d, objects: d.objects.map((o) => (ids.includes(o.id) ? f(o) : o)) }), merge);
export const move = (by: Map<string, Pt>, merge = "") =>
  edit(
    [...by.keys()],
    (o) => {
      const d = by.get(o.id);
      return o.locked || !d ? o : { ...o, x: o.x + d[0], y: o.y + d[1] };
    },
    merge,
  );

export const freshId = () => `o${crypto.randomUUID().slice(0, 8)}`;
export function add(kind: Kind, w: number, h: number, name = "", at?: Pt) {
  const d = now().design;
  if (!d) return;
  const k = Math.min(1, (d.stock.w * 0.92) / w, (d.stock.h * 0.92) / h);
  const [bw, bh] = [w * k, h * k];
  // New things step down from each other, so that two of a kind never hide one another.
  let [x, y] = at ? [at[0] - bw / 2, at[1] - bh / 2] : [(d.stock.w - bw) / 2, (d.stock.h - bh) / 2];
  while (d.objects.some((o) => Math.abs(o.x - x) < 0.5 && Math.abs(o.y - y) < 0.5) && y + bh + 2 < d.stock.h) [x, y] = [x + 2, y + 2];
  const o: Obj = { id: freshId(), name, x, y, w: bw, h: bh, rot: 0, locked: false, hidden: false, when: null, ...kind };
  change((d) => ({ ...d, objects: [...d.objects, o] }));
  select([o.id]);
}
export function remove() {
  const { design, sel } = now();
  const gone = design?.objects.filter((o) => sel.includes(o.id) && !o.locked) ?? [];
  if (!gone.length) {
    if (sel.length) say({ tone: "info", title: "This object is locked.", body: "Unlock it in the layers list first." });
    return;
  }
  change((d) => ({ ...d, objects: d.objects.filter((o) => !gone.some((g) => g.id === o.id)) }));
  select([]);
}
let clip: Obj[] = [];
export const canPaste = () => clip.length > 0;
export function copy() {
  const c = chosen(now());
  if (c.length) clip = c;
}
export function paste() {
  if (!clip.length) return;
  const copies = clip.map((o) => ({ ...o, id: freshId(), x: o.x + 2, y: o.y + 2, locked: false }));
  clip = copies;
  change((d) => ({ ...d, objects: [...d.objects, ...copies] }));
  select(copies.map((o) => o.id));
}
export function duplicate() {
  const keep = clip;
  copy();
  paste();
  clip = keep;
}
/** Move the chosen objects through the stack: one step, or all the way. */
export function restack(to: "front" | "back" | "up" | "down") {
  const { sel } = now();
  change((d) => {
    const [mine, rest] = [d.objects.filter((o) => sel.includes(o.id)), d.objects.filter((o) => !sel.includes(o.id))];
    if (!mine.length) return d;
    if (to === "front") return { ...d, objects: [...rest, ...mine] };
    if (to === "back") return { ...d, objects: [...mine, ...rest] };
    const list = [...d.objects];
    const order = to === "up" ? [...list.keys()].reverse() : [...list.keys()];
    const k = to === "up" ? 1 : -1;
    for (const i of order) {
      const [a, b] = [list[i], list[i + k]];
      if (a && b && sel.includes(a.id) && !sel.includes(b.id)) [list[i], list[i + k]] = [b, a];
    }
    return { ...d, objects: list };
  });
}
export const nudge = (dx: number, dy: number) => move(new Map(now().sel.map((i) => [i, [dx, dy] as Pt])), "nudge");
export function step(by: number, to?: number) {
  const { ids, at } = now();
  const next = Math.max(0, Math.min(ids.length - 1, to ?? at + by));
  if (next === at || !ids.length) return;
  put({ at: next });
  draw();
}
export async function setTable(id: string | null) {
  change((d) => ({ ...d, table: id }));
  await loadRows();
  draw();
}

/** Another label size. Objects keep their size, or grow and shrink along. */
export function setStock(stock: Design["stock"], scale: boolean) {
  change((d) => {
    if (!scale) return { ...d, stock };
    const k = Math.min(stock.w / d.stock.w, stock.h / d.stock.h);
    const [ox, oy] = [(stock.w - d.stock.w * k) / 2, (stock.h - d.stock.h * k) / 2];
    const pt = (n: number) => Math.round(n * k * 10) / 10;
    return {
      ...d,
      stock,
      objects: d.objects.map((o) => {
        const p = { ...o, x: ox + o.x * k, y: oy + o.y * k, w: o.w * k, h: o.h * k };
        if (p.type === "text") return { ...p, size: pt(p.size) };
        if (p.type === "barcode") return { ...p, humanSize: pt(p.humanSize) };
        if (p.type === "shape") return { ...p, strokeW: p.strokeW * k, radius: p.radius * k };
        return p;
      }),
    };
  });
}
