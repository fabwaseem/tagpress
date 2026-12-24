// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { openDialog } from "@/app/store";
import type { Entry } from "@/components/ui/overlays";
import { align, type Pt, type Side, spread } from "@/lib/geometry";
import { canPaste, chosen, copy, duplicate, edit, move, paste, redo, remove, restack, select, undo, useEditor } from "./editor";
import { nameOf } from "./kinds";

export function lineUp(side: Side) {
  const s = useEditor.getState();
  if (s.design) move(align(chosen(s), side, [s.design.stock.w, s.design.stock.h] as Pt));
}
export const spreadOut = (down: boolean) => move(spread(chosen(useEditor.getState()), down));
export function rename() {
  const o = chosen(useEditor.getState())[0];
  if (o)
    openDialog({
      kind: "name",
      title: "Name this object",
      label: "Name in the layers list",
      value: nameOf(o),
      yes: "Rename",
      run: (name) => edit([o.id], (x) => ({ ...x, name })),
    });
}
export const selectAll = () =>
  select(
    useEditor
      .getState()
      .design?.objects.filter((o) => !o.locked && !o.hidden)
      .map((o) => o.id) ?? [],
  );

export function objectMenu(_at: Pt | null): Entry[] {
  const s = useEditor.getState();
  const sel = chosen(s);
  if (!sel.length)
    return [
      { label: "Paste", keys: "Ctrl V", run: paste, off: !canPaste() },
      { label: "Select everything", keys: "Ctrl A", run: selectAll, off: !s.design?.objects.length },
      "-",
      { label: "Undo", keys: "Ctrl Z", run: undo, off: !s.past.length },
      { label: "Redo", keys: "Ctrl Y", run: redo, off: !s.future.length },
    ];
  const locked = sel.every((o) => o.locked);
  const one = sel.length === 1 ? sel[0] : undefined;
  return [
    ...(one && (one.type === "text" || one.type === "barcode")
      ? [{ label: "Edit text", keys: "Enter", off: one.locked, run: () => useEditor.setState({ typing: one.id }) }, "-" as const]
      : []),
    { label: "Copy", keys: "Ctrl C", run: copy },
    { label: "Duplicate", keys: "Ctrl D", run: duplicate },
    { label: "Paste", keys: "Ctrl V", run: paste, off: !canPaste() },
    "-",
    { label: "Bring to front", keys: "Ctrl Shift ]", run: () => restack("front") },
    { label: "Bring forward", keys: "Ctrl ]", run: () => restack("up") },
    { label: "Send backward", keys: "Ctrl [", run: () => restack("down") },
    { label: "Send to back", keys: "Ctrl Shift [", run: () => restack("back") },
    "-",
    { label: "Center across", run: () => lineUp("center"), off: locked },
    { label: "Center down", run: () => lineUp("middle"), off: locked },
    "-",
    ...(one ? [{ label: "Rename", keys: "F2", run: rename }] : []),
    { label: locked ? "Unlock" : "Lock", keys: "Ctrl L", run: () => edit(s.sel, (o) => ({ ...o, locked: !locked })) },
    { label: "Hide", keys: "Ctrl H", run: () => edit(s.sel, (o) => ({ ...o, hidden: true })) },
    "-",
    { label: "Delete", keys: "Del", run: remove, danger: true, off: locked },
  ];
}
