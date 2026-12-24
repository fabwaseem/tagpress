// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import clsx from "clsx";
import { type PointerEvent as Pe, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useApp, useUnits } from "@/app/store";
import { fitted, PieceView } from "@/components/LabelView";
import { Context } from "@/components/ui/overlays";
import {
  anchor,
  bounds,
  HANDLES,
  type Handle,
  inside,
  middle,
  nearEdge,
  type Pt,
  resize,
  snap,
  targets,
  turn,
  union,
} from "@/lib/geometry";
import type { Obj } from "@/lib/ipc";
import { show } from "@/lib/units";
import { change, chosen, edit, freshId, select, settle, useEditor } from "./editor";
import { square } from "./kinds";
import { objectMenu } from "./menus";
import { Ruler } from "./Ruler";
import { TypeBox } from "./TypeBox";

const RULER = 20;
type Drag =
  | { kind: "move"; from: Pt; start: Obj[]; moved: boolean; copy: boolean }
  | { kind: "size"; from: Pt; start: Obj; handle: Handle }
  | { kind: "turn"; start: Obj; from: number }
  | { kind: "box"; from: Pt; to: Pt; keep: string[] }
  | { kind: "pan"; from: Pt; at: Pt };

const isLine = (o: Obj) => o.type === "shape" && o.shape === "line";
/** The topmost object at a spot. One can click through an empty frame. */
function hit(objects: Obj[], p: Pt, slack: number): Obj | undefined {
  return [...objects].reverse().find((o) => {
    if (o.hidden) return false;
    if (isLine(o)) return inside(o, p, slack);
    return o.type === "shape" && !o.fill ? nearEdge(o, p, slack * 1.5) : inside(o, p);
  });
}
const CURSORS = ["ns-resize", "nesw-resize", "ew-resize", "nwse-resize"];
function cursor(h: Handle, rot: number) {
  const a = (Math.atan2(h[0], -h[1]) * 180) / Math.PI + rot;
  return CURSORS[((Math.round(a / 45) % 4) + 4) % 4];
}
const angle = (o: Obj, p: Pt) => (Math.atan2(p[1] - middle(o)[1], p[0] - middle(o)[0]) * 180) / Math.PI;

export function Canvas() {
  const s = useEditor();
  const u = useUnits();
  const flags = useApp((a) => a.settings);
  const [rulers, snapping, grid] = [flags.rulers !== "off", flags.snap !== "off", flags.grid === "on"];
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState({ w: 800, h: 500 });
  const [pan, setPan] = useState<Pt>([0, 0]);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [space, setSpace] = useState(false);
  const [mouse, setMouse] = useState<Pt | null>(null);
  const d = s.design;

  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const o = new ResizeObserver(() => setRoom({ w: el.clientWidth, h: el.clientHeight }));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.code !== "Space" || (e.target as HTMLElement).closest("input,textarea,button,[role=menu],[role=dialog]")) return;
      e.preventDefault();
      setSpace(e.type === "keydown");
    };
    window.addEventListener("keydown", key);
    window.addEventListener("keyup", key);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("keyup", key);
    };
  }, []);

  const [lw, lh] = [d?.stock.w ?? 80, d?.stock.h ?? 50];
  const edge = rulers ? RULER : 0;
  const z = s.zoom ?? Math.max(0.4, fitted(lw, lh, room.w - edge - 90, room.h - edge - 76, 14).k);
  const ox = Math.round(edge + (room.w - edge - lw * z) / 2 + pan[0]);
  const oy = Math.round(edge + (room.h - edge - lh * z) / 2 + pan[1]);
  useEffect(() => useEditor.setState({ scale: z }), [z]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new fit starts in the middle again
  useEffect(() => {
    if (s.zoom === null) setPan([0, 0]);
  }, [s.zoom, lw, lh]);

  const at = useCallback(
    (e: { clientX: number; clientY: number }): Pt => {
      const r = box.current?.getBoundingClientRect();
      return [(e.clientX - (r?.left ?? 0) - ox) / z, (e.clientY - (r?.top ?? 0) - oy) / z];
    },
    [ox, oy, z],
  );
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      if (e.ctrlKey || e.metaKey) {
        const next = Math.min(60, Math.max(0.4, z * Math.exp(-e.deltaY * 0.0016)));
        const p = at(e);
        // The spot under the pointer stays there.
        setPan(([x, y]) => [x + (p[0] - lw / 2) * (z - next), y + (p[1] - lh / 2) * (z - next)]);
        useEditor.setState({ zoom: next });
      } else setPan(([x, y]) => [x - (e.shiftKey ? e.deltaY : e.deltaX), y - (e.shiftKey ? 0 : e.deltaY)]);
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  }, [z, at, lw, lh]);

  if (!d) return <div ref={box} className="bench flex-1" />;
  const sel = chosen(s);
  const linesWithout = (skip: string[]) => {
    const others = d.objects.filter((o) => !skip.includes(o.id) && !o.hidden).map((o) => bounds(o));
    return targets(lw, lh, others, Math.min(3, lw / 12, lh / 12));
  };

  const down = (e: Pe) => {
    if (e.button === 1 || (e.button === 0 && space)) {
      box.current?.setPointerCapture(e.pointerId);
      return setDrag({ kind: "pan", from: [e.clientX, e.clientY], at: pan });
    }
    const p = at(e);
    const o = hit(d.objects, p, 5 / z);
    if (e.button === 2) {
      setMouse(p);
      if (!o) select([]);
      else if (!s.sel.includes(o.id)) select([o.id]);
      return;
    }
    if (e.button !== 0) return;
    if (s.typing) useEditor.setState({ typing: null });
    box.current?.focus({ preventScroll: true });
    box.current?.setPointerCapture(e.pointerId);
    if (!o || o.locked) {
      if (o) select([o.id]);
      else if (!e.shiftKey) select([]);
      return setDrag({ kind: "box", from: p, to: p, keep: e.shiftKey ? s.sel : o ? [o.id] : [] });
    }
    let ids = s.sel;
    if (e.shiftKey) ids = ids.includes(o.id) ? ids.filter((i) => i !== o.id) : [...ids, o.id];
    else if (!ids.includes(o.id)) ids = [o.id];
    if (ids !== s.sel) select(ids);
    settle();
    setDrag({ kind: "move", from: p, start: d.objects.filter((x) => ids.includes(x.id) && !x.locked), moved: false, copy: e.altKey });
  };

  const carry = (g: Extract<Drag, { kind: "move" }>, p: Pt, e: Pe, reach: number, step: number) => {
    let [dx, dy] = [p[0] - g.from[0], p[1] - g.from[1]];
    if ((!g.moved && Math.hypot(dx, dy) * z < 3) || !g.start.length) return;
    if (e.shiftKey) {
      if (Math.abs(dx) > Math.abs(dy)) dy = 0;
      else dx = 0;
    }
    const ids = g.start.map((o) => o.id);
    if (!g.moved) {
      // With Alt the originals stay behind, and copies are carried.
      if (g.copy) change((k) => ({ ...k, objects: [...g.start.map((o) => ({ ...o, id: freshId() })), ...k.objects] }), "drag");
      setDrag({ ...g, moved: true });
    }
    const b = union(g.start.map((o) => bounds(o)));
    const n = reach || step ? snap([b[0] + dx, b[1] + dy, b[2], b[3]], linesWithout(ids), reach, step) : null;
    if (n) {
      dx += e.shiftKey && dx === 0 ? 0 : n.d[0];
      dy += e.shiftKey && dy === 0 ? 0 : n.d[1];
    }
    useEditor.setState({ guides: n?.guides ?? { x: [], y: [] } });
    edit(
      ids,
      (o) => {
        const from = g.start.find((x) => x.id === o.id);
        return from ? { ...o, x: from.x + dx, y: from.y + dy } : o;
      },
      "drag",
    );
  };
  const pull = (g: Extract<Drag, { kind: "size" }>, p: Pt, e: Pe, reach: number, step: number) => {
    const o = g.start;
    const by: Pt = [p[0] - g.from[0], p[1] - g.from[1]];
    const corner = g.handle[0] !== 0 && g.handle[1] !== 0;
    const keep = square(o) || ((o.type === "image" || o.type === "symbol") && corner ? !e.shiftKey : e.shiftKey);
    const min = isLine(o) ? 0.1 : 0.5;
    let n = resize(o, g.handle, by, keep, min);
    if ((reach || step) && !o.rot && !keep) {
      const k = snap([n.x, n.y, n.w, n.h], linesWithout([o.id]), reach, step, g.handle);
      n = resize(o, g.handle, [by[0] + k.d[0], by[1] + k.d[1]], false, min);
      useEditor.setState({ guides: k.guides });
    }
    edit([o.id], () => n, "drag");
  };
  const moveTo = (e: Pe) => {
    const p = at(e);
    setMouse(p);
    if (!drag) return;
    const reach = snapping && !e.ctrlKey ? 6 / z : 0;
    const step = grid && !e.ctrlKey ? (u === "mm" ? 1 : 25.4 / 16) : 0;
    if (drag.kind === "pan") setPan([drag.at[0] + e.clientX - drag.from[0], drag.at[1] + e.clientY - drag.from[1]]);
    else if (drag.kind === "box") setDrag({ ...drag, to: p });
    else if (drag.kind === "move") carry(drag, p, e, reach, step);
    else if (drag.kind === "size") pull(drag, p, e, reach, step);
    else {
      const free = drag.start.rot + angle(drag.start, p) - drag.from;
      const square = Math.round(free / 90) * 90;
      const rot = e.shiftKey ? Math.round(free / 15) * 15 : Math.abs(free - square) < 3 ? square : Math.round(free * 10) / 10;
      edit([drag.start.id], (o) => ({ ...o, rot: ((rot % 360) + 360) % 360 }), "drag");
    }
  };
  const up = () => {
    if (drag?.kind === "box") {
      const [x, y] = [Math.min(drag.from[0], drag.to[0]), Math.min(drag.from[1], drag.to[1])];
      const [w, h] = [Math.abs(drag.from[0] - drag.to[0]), Math.abs(drag.from[1] - drag.to[1])];
      if (w * z > 4 || h * z > 4) {
        const caught = d.objects.filter((o) => {
          const b = bounds(o);
          return !o.locked && !o.hidden && b[0] >= x && b[1] >= y && b[0] + b[2] <= x + w && b[1] + b[3] <= y + h;
        });
        select([...new Set([...drag.keep, ...caught.map((o) => o.id)])]);
      }
    }
    settle();
    setDrag(null);
    useEditor.setState({ guides: { x: [], y: [] } });
  };
  const grab = (e: Pe, g: Drag) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    box.current?.setPointerCapture(e.pointerId);
    settle();
    setDrag(g);
  };

  const px = ([x, y]: Pt): Pt => [ox + x * z, oy + y * z];
  const one = sel.length === 1 ? sel[0] : undefined;
  const typing = d.objects.find((o) => o.id === s.typing);
  const poly = (o: Obj) =>
    HANDLES.filter((h) => h[0] && h[1])
      .map((h) => px(anchor(o, h)).join(","))
      .join(" ");
  const live = one && !one.locked && !typing ? one : undefined;
  const handles = !live
    ? []
    : isLine(live)
      ? HANDLES.filter((h) => h[0] && !h[1])
      : HANDLES.filter((h) => (h[0] && h[1]) || (h[0] ? live.h : live.w) * z > 34);
  const top = live && anchor(live, [0, -1]);
  const lift = live && turn([0, -22 / z], live.rot);
  const knob = top && lift && { from: px(top), to: px([top[0] + lift[0], top[1] + lift[1]]) };
  const over =
    s.label?.pieces.filter((p) => p.ink && (p.ink[0] < 0 || p.ink[1] < 0 || p.ink[0] + p.ink[2] > lw || p.ink[1] + p.ink[3] > lh)) ?? [];
  const shift = (id: string) => {
    const [a, b] = [s.drawn?.objects.find((o) => o.id === id), d.objects.find((o) => o.id === id)];
    // Between two drawings, a dragged object is simply carried along.
    return a && b && (a.x !== b.x || a.y !== b.y) && a.w === b.w ? `translate(${b.x - a.x} ${b.y - a.y})` : undefined;
  };
  const cell = u === "mm" ? 5 : 6.35;
  const quiet = one?.type === "barcode" ? s.label?.pieces.find((p) => p.id === one.id)?.bar?.quiet : undefined;

  return (
    <Context items={() => objectMenu(mouse)} className="flex min-h-0 min-w-0 flex-1">
      <div
        ref={box}
        role="application"
        aria-label="Label design area"
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the design area takes arrow keys
        tabIndex={0}
        data-canvas
        data-scale={z}
        data-origin={`${ox},${oy}`}
        className={clsx("bench flex-1 touch-none overflow-hidden outline-none", (space || drag?.kind === "pan") && "cursor-grab")}
        onPointerDown={down}
        onPointerMove={moveTo}
        onPointerUp={up}
        onPointerCancel={up}
        onPointerLeave={() => !drag && setMouse(null)}
        onDoubleClick={(e) => {
          const o = hit(d.objects, at(e), 5 / z);
          if (o && !o.locked && (o.type === "text" || o.type === "barcode")) useEditor.setState({ typing: o.id, sel: [o.id] });
        }}
      >
        <svg aria-hidden className="absolute inset-0 size-full">
          {s.label && (
            <g transform={`translate(${ox} ${oy}) scale(${z})`}>
              <path className="label-shadow" d={s.label.outline} fill={d.paper} fillRule="evenodd" />
              <clipPath id="cut">
                <path d={s.label.outline} clipRule="evenodd" />
              </clipPath>
              {/* What hangs over the edge shows faintly: it will not be on the label. */}
              <g opacity={0.22}>
                {over.map((p) => (
                  <PieceView key={p.id} piece={p} shift={shift(p.id)} />
                ))}
              </g>
              <g clipPath="url(#cut)">
                {s.label.pieces.map((p) => (p.id === s.typing ? null : <PieceView key={p.id} piece={p} shift={shift(p.id)} />))}
              </g>
              {grid && z > 2 && (
                <>
                  <pattern id="grid" width={cell} height={cell} patternUnits="userSpaceOnUse">
                    <path d={`M${cell} 0H0V${cell}`} fill="none" stroke="#1b1610" strokeOpacity={0.25} strokeWidth={1 / z} />
                  </pattern>
                  <rect width={lw} height={lh} fill="url(#grid)" clipPath="url(#cut)" />
                </>
              )}
            </g>
          )}
          {quiet && (
            <rect
              x={px([quiet[0], 0])[0]}
              y={px([0, quiet[1]])[1]}
              width={quiet[2] * z}
              height={quiet[3] * z}
              fill="none"
              stroke="#1b1610"
              strokeOpacity={0.6}
              strokeDasharray="3 3"
            />
          )}
          {s.guides.x.map((x) => (
            <line key={`x${x}`} x1={ox + x * z} x2={ox + x * z} y1={0} y2={room.h} stroke="#a8210f" />
          ))}
          {s.guides.y.map((y) => (
            <line key={`y${y}`} y1={oy + y * z} y2={oy + y * z} x1={0} x2={room.w} stroke="#a8210f" />
          ))}
          {sel.map((o) => (
            <g key={o.id}>
              <polygon points={poly(o)} fill="none" stroke="#fffdf8" strokeWidth={3} strokeOpacity={0.8} />
              <polygon points={poly(o)} fill="none" stroke="#17130e" strokeWidth={1.25} strokeDasharray={o.locked ? "4 3" : undefined} />
            </g>
          ))}
          {drag?.kind === "box" && (
            <rect
              x={ox + Math.min(drag.from[0], drag.to[0]) * z}
              y={oy + Math.min(drag.from[1], drag.to[1]) * z}
              width={Math.abs(drag.from[0] - drag.to[0]) * z}
              height={Math.abs(drag.from[1] - drag.to[1]) * z}
              fill="#ffcf0033"
              stroke="#17130e"
            />
          )}
          {live && knob && (
            <>
              <line x1={knob.from[0]} y1={knob.from[1]} x2={knob.to[0]} y2={knob.to[1]} stroke="#17130e" />
              <circle
                data-turn
                cx={knob.to[0]}
                cy={knob.to[1]}
                r={5.5}
                fill="#ffcf00"
                stroke="#17130e"
                strokeWidth={1.25}
                className="cursor-grab"
                onPointerDown={(e) => grab(e, { kind: "turn", start: live, from: angle(live, at(e)) })}
              />
            </>
          )}
          {live &&
            handles.map((h) => {
              const [x, y] = px(anchor(live, h));
              return (
                <g key={h.join()}>
                  <rect x={x - 4} y={y - 4} width={8} height={8} fill="#ffcf00" stroke="#17130e" strokeWidth={1.25} />
                  <rect
                    data-handle={h.join()}
                    x={x - 9}
                    y={y - 9}
                    width={18}
                    height={18}
                    fill="transparent"
                    style={{ cursor: cursor(h, live.rot) }}
                    onPointerDown={(e) => grab(e, { kind: "size", from: at(e), start: live, handle: h })}
                  />
                </g>
              );
            })}
        </svg>
        {drag && drag.kind !== "box" && drag.kind !== "pan" && one && mouse && (
          <div
            className="num pointer-events-none absolute rounded bg-bar px-1.5 py-0.5 text-sm text-on-bar"
            style={{ left: ox + mouse[0] * z + 14, top: oy + mouse[1] * z + 16 }}
          >
            {drag.kind === "move"
              ? `${show(one.x, u)}, ${show(one.y, u)} ${u}`
              : drag.kind === "size"
                ? `${show(one.w, u)} × ${show(one.h, u)} ${u}`
                : `${Math.round(one.rot * 10) / 10}°`}
          </div>
        )}
        {typing && <TypeBox key={typing.id} obj={typing} at={px([typing.x, typing.y])} z={z} room={room} />}
        {rulers && (
          <>
            <Ruler length={room.w} origin={ox} z={z} u={u} span={lw} mark={mouse?.[0]} />
            <Ruler down length={room.h} origin={oy} z={z} u={u} span={lh} mark={mouse?.[1]} />
            <div className="press absolute top-0 left-0 grid size-5 place-items-center border-r border-b border-line-2 bg-card text-[11px]">
              {u}
            </div>
          </>
        )}
      </div>
    </Context>
  );
}
