// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import {
  IconAlertTriangle,
  IconBarcode,
  IconEye,
  IconEyeOff,
  IconFilter,
  IconLock,
  IconLockOpen,
  IconMoodSmile,
  IconPhoto,
  IconQrcode,
  IconSquare,
  IconTypography,
} from "@tabler/icons-react";
import clsx from "clsx";
import { type PointerEvent, useRef, useState } from "react";
import { Context } from "@/components/ui/overlays";
import type { Obj } from "@/lib/ipc";
import { change, edit, select, useEditor } from "./editor";
import { nameOf, square } from "./kinds";
import { objectMenu, rename } from "./menus";

const iconOf = (o: Obj) =>
  o.type === "text"
    ? IconTypography
    : o.type === "barcode"
      ? square(o)
        ? IconQrcode
        : IconBarcode
      : o.type === "image"
        ? IconPhoto
        : o.type === "symbol"
          ? IconMoodSmile
          : IconSquare;

/** Front objects first, as they lie on the label. */
export function Layers() {
  const objects = useEditor((s) => s.design?.objects);
  const sel = useEditor((s) => s.sel);
  const issues = useEditor((s) => s.label?.issues);
  const [over, setOver] = useState<number | null>(null);
  const box = useRef<HTMLUListElement>(null);
  const list = [...(objects ?? [])].reverse();
  // Rows are dragged with the pointer: the system's own dragging is kept for files.
  const hold = (e: PointerEvent, id: string) => {
    if (e.button !== 0) return;
    const ul = box.current;
    if (!ul) return;
    const start = e.clientY;
    const spot = (y: number) => Math.max(0, Math.min(list.length, Math.round((y - ul.getBoundingClientRect().top) / 28)));
    let to: number | null = null;
    const onMove = (m: globalThis.PointerEvent) => {
      if (to === null && Math.abs(m.clientY - start) < 5) return;
      to = spot(m.clientY);
      setOver(to);
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      setOver(null);
      if (to === null) return;
      const at = to;
      change((d) => {
        const back = [...d.objects].reverse();
        const from = back.findIndex((o) => o.id === id);
        const [o] = back.splice(from, 1);
        if (!o || at === from || at === from + 1) return d;
        back.splice(at > from ? at - 1 : at, 0, o);
        return { ...d, objects: back.reverse() };
      });
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp, { once: true });
  };
  if (!list.length)
    return <p className="p-3 text-ink-2">Objects on the label are listed here. Add text or a barcode from the tools on the left.</p>;
  return (
    <Context items={() => objectMenu(null)} className="min-h-0 flex-1 overflow-auto p-1">
      <ul ref={box} aria-label="Layers">
        {list.map((o, i) => {
          const Icon = iconOf(o);
          const worst = issues?.filter((x) => x.object === o.id).sort((a) => (a.level === "stop" ? -1 : 1))[0];
          return (
            <li
              key={o.id}
              onPointerDown={(e) => hold(e, o.id)}
              className={clsx(
                "group relative flex h-7 items-center rounded pr-1",
                sel.includes(o.id) ? "bg-tape text-on-tape" : "hover:bg-hover",
                over === i && "shadow-[0_-2px_0_var(--ink)]",
                over === list.length && i === list.length - 1 && "shadow-[0_2px_0_var(--ink)]",
              )}
            >
              <button
                type="button"
                aria-pressed={sel.includes(o.id)}
                onClick={(e) =>
                  select(e.ctrlKey || e.shiftKey ? (sel.includes(o.id) ? sel.filter((x) => x !== o.id) : [...sel, o.id]) : [o.id])
                }
                onContextMenu={() => !sel.includes(o.id) && select([o.id])}
                onDoubleClick={rename}
                className={clsx("flex h-full min-w-0 flex-1 items-center gap-2 px-2 text-left", o.hidden && "opacity-50")}
              >
                <Icon size={16} stroke={1.75} className="shrink-0" />
                <span className="truncate">{nameOf(o)}</span>
                {o.when && <IconFilter size={13} aria-label="Has a condition" className="shrink-0 opacity-70" />}
                {worst && (
                  <IconAlertTriangle
                    size={14}
                    aria-label={worst.message}
                    className={clsx("shrink-0", worst.level === "stop" && !sel.includes(o.id) && "text-stop")}
                  />
                )}
              </button>
              <button
                type="button"
                aria-label={o.locked ? "Unlock" : "Lock"}
                onClick={() => edit([o.id], (x) => ({ ...x, locked: !x.locked }))}
                className={clsx(
                  "grid size-6 place-items-center rounded opacity-0 group-hover:opacity-100 hover:bg-black/10 focus-visible:opacity-100",
                  o.locked && "opacity-100",
                )}
              >
                {o.locked ? <IconLock size={14} /> : <IconLockOpen size={14} />}
              </button>
              <button
                type="button"
                aria-label={o.hidden ? "Show" : "Hide"}
                onClick={() => edit([o.id], (x) => ({ ...x, hidden: !x.hidden }))}
                className={clsx(
                  "grid size-6 place-items-center rounded opacity-0 group-hover:opacity-100 hover:bg-black/10 focus-visible:opacity-100",
                  o.hidden && "opacity-100",
                )}
              >
                {o.hidden ? <IconEyeOff size={14} /> : <IconEye size={14} />}
              </button>
            </li>
          );
        })}
      </ul>
    </Context>
  );
}
