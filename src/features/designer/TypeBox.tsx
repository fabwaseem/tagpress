// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useEffect, useRef } from "react";
import type { Obj } from "@/lib/ipc";
import { edit, settle, useEditor } from "./editor";
import { FieldButton, insertInto } from "./FieldMenu";

/** Typing on the label itself. Fields show in their braces. */
export function TypeBox({ obj, at, z, room }: { obj: Obj; at: [number, number]; z: number; room: { w: number; h: number } }) {
  const area = useRef<HTMLTextAreaElement>(null);
  const text = obj.type === "text" ? obj.text : obj.type === "barcode" ? obj.data : "";
  const set = (v: string) =>
    edit([obj.id], (o) => (o.type === "text" ? { ...o, text: v } : o.type === "barcode" ? { ...o, data: v } : o), `type${obj.id}`);
  const done = () => {
    settle();
    useEditor.setState({ typing: null });
    document.querySelector<HTMLElement>("[data-canvas]")?.focus();
  };
  useEffect(() => {
    settle();
    area.current?.focus();
    area.current?.select();
  }, []);
  const [w, h] = [Math.max(230, obj.w * z + 12), Math.max(58, Math.min(260, obj.h * z + 12))];
  const px = obj.type === "text" ? Math.max(14, Math.min(28, (obj.size * z * 25.4) / 72)) : 14;
  return (
    <div
      className="absolute flex flex-col rounded border border-on-tape bg-field shadow-float"
      style={{ left: Math.max(24, Math.min(at[0] - 6, room.w - w - 8)), top: Math.max(24, Math.min(at[1] - 6, room.h - h - 44)), width: w }}
      onPointerDown={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
    >
      <textarea
        ref={area}
        aria-label={obj.type === "text" ? "Text on the label" : "Barcode data on the label"}
        value={text}
        spellCheck={false}
        onChange={(e) => set(e.target.value)}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Escape" || (e.key === "Enter" && (e.ctrlKey || obj.type === "barcode"))) {
            e.preventDefault();
            done();
          }
        }}
        style={{ height: h, fontSize: px, lineHeight: 1.25, textAlign: obj.type === "text" ? obj.align : "left" }}
        className="w-full resize-none bg-transparent p-1.5 outline-none"
      />
      <div className="flex items-center justify-between border-t border-line bg-card px-1.5 py-1 text-sm text-ink-2">
        <FieldButton onPick={(t) => insertInto(area.current, text, t, set)} />
        <span>Esc when done</span>
      </div>
    </div>
  );
}
