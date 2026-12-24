// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import {
  IconBarcode,
  IconBolt,
  IconBraces,
  IconFileImport,
  IconFolderOpen,
  IconHistory,
  IconKeyboard,
  IconMoon,
  IconNumbers,
  IconPlus,
  IconPrinter,
  IconRuler2,
  IconSettings,
  IconSquareRounded,
  IconTable,
  IconTag,
  IconTypography,
  IconZoomCheck,
} from "@tabler/icons-react";
import { queries } from "@/app/query";
import { fail, go, openDialog, setting, units, useApp } from "@/app/store";
import type { Icon } from "@/components/ui/controls";
import { ipc, type Saved, type Table } from "@/lib/ipc";
import { addCode, addPicture, addShape, addSymbol, addText } from "../designer/DesignScreen";
import { openDesign, useEditor } from "../designer/editor";
import { SYMBOLOGIES } from "../designer/kinds";
import { exportLabel, newLabel, openFile, openPrint } from "../library/actions";
import { importFile } from "../records/RecordsScreen";

export interface Command {
  id: string;
  label: string;
  group: string;
  icon: Icon;
  keys?: string;
  run: () => void;
}
export const SHORTCUTS: [string, [string, string][]][] = [
  [
    "Everywhere",
    [
      ["Ctrl K", "Find any command"],
      ["Ctrl 1 to 5", "Labels, Records, Check, Print, History"],
      ["Ctrl N", "New label"],
      ["Ctrl O", "Open a label file"],
      ["Ctrl P", "Go to Print"],
      ["Ctrl Shift P", "Quick print window"],
      ["Ctrl ,", "Settings"],
      ["F1", "This list"],
    ],
  ],
  [
    "Add to a label",
    [
      ["T", "Text"],
      ["B", "Barcode"],
      ["Q", "QR code"],
      ["R", "Box"],
      ["L", "Line"],
      ["S", "Symbol"],
      ["P", "Picture"],
    ],
  ],
  [
    "On a label",
    [
      ["Enter", "Edit text"],
      ["Arrows", "Move by 0.5 mm"],
      ["Shift arrows", "Move by 5 mm"],
      ["Tab", "Next object"],
      ["Ctrl D", "Duplicate"],
      ["Alt drag", "Drag a copy"],
      ["Ctrl ] and [", "Forward, backward"],
      ["Ctrl L", "Lock or unlock"],
      ["Ctrl H", "Hide or show"],
      ["Ctrl B, Ctrl I", "Bold, italic"],
      ["Delete", "Remove"],
      ["Ctrl Z, Ctrl Y", "Undo, redo"],
    ],
  ],
  [
    "View",
    [
      ["Page Down, Page Up", "Next, previous record"],
      ["Ctrl + and −", "Larger, smaller"],
      ["Ctrl 0", "Fit the window"],
      ["Space drag", "Move the view"],
    ],
  ],
  [
    "Records",
    [
      ["Enter or F2", "Edit a cell"],
      ["Space", "Pick a row"],
      ["Delete", "Empty a cell"],
      ["Ctrl V", "Paste cells"],
    ],
  ],
];

export function commands(): Command[] {
  const s = useApp.getState();
  const out: Command[] = [
    { id: "labels", label: "Labels", group: "Go to", icon: IconTag, keys: "Ctrl 1", run: () => go("labels") },
    { id: "records", label: "Records", group: "Go to", icon: IconTable, keys: "Ctrl 2", run: () => go("records") },
    { id: "check", label: "Check the labels", group: "Go to", icon: IconZoomCheck, keys: "Ctrl 3", run: () => go("check") },
    {
      id: "print",
      label: "Print",
      group: "Go to",
      icon: IconPrinter,
      keys: "Ctrl 4",
      run: () => openPrint(useEditor.getState().design?.id),
    },
    { id: "history", label: "History", group: "Go to", icon: IconHistory, keys: "Ctrl 5", run: () => go("history") },
    {
      id: "quick",
      label: "Quick print window",
      group: "Go to",
      icon: IconBolt,
      keys: "Ctrl Shift P",
      run: () => ipc.openQuick().catch(fail),
    },
    { id: "new", label: "New label", group: "Do", icon: IconPlus, keys: "Ctrl N", run: newLabel },
    { id: "open", label: "Open a label file", group: "Do", icon: IconFolderOpen, keys: "Ctrl O", run: () => openFile() },
    { id: "import", label: "Import a table from Excel or CSV", group: "Do", icon: IconFileImport, run: importFile },
    { id: "paste", label: "Paste cells as a new table", group: "Do", icon: IconFileImport, run: () => openDialog({ kind: "paste" }) },
    { id: "counters", label: "Counters", group: "Do", icon: IconNumbers, run: () => openDialog({ kind: "counters" }) },
    {
      id: "units",
      label: units() === "mm" ? "Work in inches" : "Work in millimetres",
      group: "Do",
      icon: IconRuler2,
      run: () => setting("units", units() === "mm" ? "in" : "mm"),
    },
    {
      id: "theme",
      label: document.documentElement.dataset.theme === "dark" ? "Light appearance" : "Dark appearance",
      group: "Do",
      icon: IconMoon,
      run: () => setting("theme", document.documentElement.dataset.theme === "dark" ? "light" : "dark"),
    },
    { id: "settings", label: "Settings", group: "Do", icon: IconSettings, keys: "Ctrl ,", run: () => openDialog({ kind: "settings" }) },
    { id: "keys", label: "Shortcuts", group: "Do", icon: IconKeyboard, keys: "F1", run: () => openDialog({ kind: "keys" }) },
  ];
  if (s.screen === "design" && useEditor.getState().design)
    out.push(
      { id: "text", label: "Add text", group: "This label", icon: IconTypography, keys: "T", run: addText },
      ...(Object.keys(SYMBOLOGIES) as (keyof typeof SYMBOLOGIES)[]).map((k) => ({
        id: k,
        label: `Add ${SYMBOLOGIES[k].name}`,
        group: "This label",
        icon: IconBarcode,
        run: () => addCode(k),
      })),
      { id: "box", label: "Add a box", group: "This label", icon: IconSquareRounded, keys: "R", run: () => addShape("rect") },
      { id: "symbol", label: "Add a symbol", group: "This label", icon: IconSquareRounded, keys: "S", run: addSymbol },
      { id: "picture", label: "Add a picture", group: "This label", icon: IconSquareRounded, keys: "P", run: addPicture },
      { id: "pdf", label: "Save this label as PDF", group: "This label", icon: IconFolderOpen, run: () => exportLabel("pdf") },
      { id: "png", label: "Save this label as pictures", group: "This label", icon: IconFolderOpen, run: () => exportLabel("png") },
      { id: "zpl", label: "Show ZPL code", group: "This label", icon: IconBraces, run: () => exportLabel("zpl") },
      { id: "tspl", label: "Show TSPL code", group: "This label", icon: IconBraces, run: () => exportLabel("tspl") },
    );
  for (const d of queries.getQueryData<Saved[]>(["designs"]) ?? [])
    out.push({ id: `d${d.design.id}`, label: d.design.name, group: "Open a label", icon: IconTag, run: () => openDesign(d.design) });
  for (const t of queries.getQueryData<Table[]>(["tables"]) ?? [])
    out.push({
      id: `t${t.id}`,
      label: t.name,
      group: "Open a table",
      icon: IconTable,
      run: () => {
        setting("table", t.id);
        go("records");
      },
    });
  return out;
}
