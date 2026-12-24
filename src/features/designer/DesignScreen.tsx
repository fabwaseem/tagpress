// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import {
  IconAlertTriangle,
  IconArrowBackUp,
  IconArrowForwardUp,
  IconArrowLeft,
  IconBarcode,
  IconCheck,
  IconCircleX,
  IconDots,
  IconGrid4x4,
  IconLayersIntersect,
  IconMagnet,
  IconMinus,
  IconMoodSmile,
  IconPhoto,
  IconPlus,
  IconPrinter,
  IconRuler2,
  IconShape,
  IconTypography,
  IconZoomScan,
} from "@tabler/icons-react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import clsx from "clsx";
import { useEffect } from "react";
import { useSymbols } from "@/app/query";
import { fail, go, openDialog, setting, useApp } from "@/app/store";
import { fitted } from "@/components/LabelView";
import { Button, IconButton, Tip } from "@/components/ui/controls";
import { type Entry, Menu } from "@/components/ui/overlays";
import { type BarcodeKind, type Figure, ipc } from "@/lib/ipc";
import { exportLabel, openPrint } from "../library/actions";
import { Canvas } from "./Canvas";
import {
  add,
  change,
  chosen,
  closeDesign,
  copy,
  duplicate,
  edit,
  nudge,
  paste,
  redo,
  remove,
  restack,
  save,
  select,
  settle,
  step,
  undo,
  useEditor,
} from "./editor";
import { Inspector } from "./Inspector";
import { FIGURES, SYMBOLOGIES } from "./kinds";
import { Layers } from "./Layers";
import { rename, selectAll } from "./menus";
import { RollStrip } from "./RollStrip";

const INK = "#16130f";
const FULL = 96 / 25.4;

export function addText() {
  const d = useEditor.getState().design;
  if (!d) return;
  const pt = Math.max(5, Math.min(36, Math.round(d.stock.h * 0.42)));
  add(
    {
      type: "text",
      text: "Your text",
      font: "Barlow",
      weight: 600,
      italic: false,
      size: pt,
      align: "left",
      valign: "top",
      leading: 1.15,
      tracking: 0,
      fit: "shrink",
      color: INK,
      caps: false,
    },
    d.stock.w * 0.6,
    (pt * 1.4 * 25.4) / 72,
  );
}
export function addCode(symbology: BarcodeKind["symbology"]) {
  const k = SYMBOLOGIES[symbology];
  add(
    {
      type: "barcode",
      symbology,
      data: k.sample,
      human: ["qr", "datamatrix", "gs1datamatrix"].includes(symbology) ? "none" : "below",
      humanSize: 8,
      font: "Barlow",
      color: INK,
      ecc: "M",
      bearer: symbology === "itf14",
    },
    k.w,
    k.h,
  );
}
export function addShape(shape: Figure) {
  const d = useEditor.getState().design;
  if (!d) return;
  const s = Math.min(d.stock.w, d.stock.h) * 0.4;
  if (shape === "line") add({ type: "shape", shape, fill: null, stroke: INK, strokeW: 0.4, radius: 0, dash: false }, d.stock.w * 0.6, 0.4);
  else add({ type: "shape", shape, fill: null, stroke: INK, strokeW: 0.5, radius: 0, dash: false }, shape === "rect" ? s * 1.6 : s, s);
}
export function addPicture() {
  openDialog({
    kind: "pictures",
    done: (asset, w, h) => {
      const d = useEditor.getState().design;
      if (!d) return;
      const f = fitted(w, h, d.stock.w * 0.5, d.stock.h * 0.6, 1000);
      add({ type: "image", asset, fit: "contain", tone: "dots", threshold: 128 }, f.width, f.height);
    },
  });
}
export const addSymbol = () =>
  openDialog({
    kind: "symbols",
    done: (symbol) => {
      const d = useEditor.getState().design;
      const s = d ? Math.min(14, d.stock.h * 0.4, d.stock.w * 0.4) : 10;
      add({ type: "symbol", symbol, color: INK, heft: 1 }, s, s);
    },
  });
const codeEntries: Entry[] = [
  {
    group: "Shops",
    items: (["ean13", "upca", "ean8", "upce"] as const).map((k) => ({
      label: `${SYMBOLOGIES[k].name}: ${SYMBOLOGIES[k].use.toLowerCase().replace("usa", "USA").replace("canada", "Canada")}`,
      run: () => addCode(k),
    })),
  },
  {
    group: "Stock and orders",
    items: (["code128", "code39", "itf"] as const).map((k) => ({
      label: `${SYMBOLOGIES[k].name}: ${SYMBOLOGIES[k].use.toLowerCase()}`,
      run: () => addCode(k),
    })),
  },
  {
    group: "Squares",
    items: (["qr", "datamatrix"] as const).map((k) => ({
      label: `${SYMBOLOGIES[k].name}: ${SYMBOLOGIES[k].use.toLowerCase()}`,
      run: () => addCode(k),
    })),
  },
  {
    group: "Supply chain",
    items: (["gs1128", "gs1datamatrix", "itf14"] as const).map((k) => ({
      label: `${SYMBOLOGIES[k].name}: ${SYMBOLOGIES[k].use.toLowerCase()}`,
      run: () => addCode(k),
    })),
  },
];

export function zoomBy(k: number) {
  const s = useEditor.getState();
  useEditor.setState({ zoom: Math.min(60, Math.max(0.4, s.scale * k)) });
}

/** Pictures dropped or pasted onto the label. */
async function takePicture(get: () => Promise<{ id: string; w: number; h: number }>) {
  try {
    const a = await get();
    const d = useEditor.getState().design;
    if (!d) return;
    const f = fitted(a.w, a.h, d.stock.w * 0.5, d.stock.h * 0.6, 1000);
    add({ type: "image", asset: a.id, fit: "contain", tone: "dots", threshold: 128 }, f.width, f.height);
  } catch (e) {
    fail(e);
  }
}

function useKeys() {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      const app = useApp.getState();
      if (app.dialog || app.palette || document.querySelector("[role=menu],[role=listbox]")) return;
      const typing = el.closest("input,textarea,[contenteditable]");
      const ctrl = e.ctrlKey || e.metaKey;
      const s = useEditor.getState();
      const is = (k: string) => e.key.toLowerCase() === k;
      const run = (f: () => void) => {
        e.preventDefault();
        f();
      };
      if (e.key === "PageDown") return run(() => step(1));
      if (e.key === "PageUp") return run(() => step(-1));
      if (typing) return;
      if (ctrl && is("z")) return run(e.shiftKey ? redo : undo);
      if (ctrl && is("y")) return run(redo);
      if (ctrl && is("a")) return run(selectAll);
      if (ctrl && is("c")) return run(copy);
      if (ctrl && is("x"))
        return run(() => {
          copy();
          remove();
        });
      if (ctrl && is("d")) return run(duplicate);
      if (ctrl && (e.code === "BracketRight" || e.code === "BracketLeft")) {
        const up = e.code === "BracketRight";
        return run(() => restack(e.shiftKey ? (up ? "front" : "back") : up ? "up" : "down"));
      }
      const sel = chosen(s);
      if (ctrl && is("l")) return run(() => edit(s.sel, (o) => ({ ...o, locked: !sel.every((x) => x.locked) })));
      if (ctrl && is("h")) return run(() => edit(s.sel, (o) => ({ ...o, hidden: !o.hidden })));
      if (ctrl && is("b")) return run(() => edit(s.sel, (o) => (o.type === "text" ? { ...o, weight: o.weight >= 600 ? 400 : 700 } : o)));
      if (ctrl && is("i")) return run(() => edit(s.sel, (o) => (o.type === "text" ? { ...o, italic: !o.italic } : o)));
      if (ctrl && is("0")) return run(() => useEditor.setState({ zoom: null }));
      if (ctrl && (is("=") || is("+"))) return run(() => zoomBy(1.25));
      if (ctrl && is("-")) return run(() => zoomBy(0.8));
      if (ctrl || e.altKey) return;
      if (e.key === "Delete" || e.key === "Backspace") return run(remove);
      if (e.key === "Escape") return s.sel.length ? run(() => select([])) : undefined;
      if (e.key === "F2" && sel.length === 1) return run(rename);
      const inCanvas = el === document.body || el.closest("[data-canvas]");
      if (!inCanvas) return;
      const one = sel.length === 1 ? sel[0] : undefined;
      if (e.key === "Enter" && one && !one.locked && (one.type === "text" || one.type === "barcode"))
        return run(() => useEditor.setState({ typing: one.id }));
      const d = e.shiftKey ? 5 : 0.5;
      const arrows: Record<string, [number, number]> = { ArrowLeft: [-d, 0], ArrowRight: [d, 0], ArrowUp: [0, -d], ArrowDown: [0, d] };
      const by = arrows[e.key];
      if (by && s.sel.length) return run(() => nudge(...by));
      if (e.key === "Tab" && s.design?.objects.length && el.closest("[data-canvas]")) {
        const list = s.design.objects.filter((o) => !o.hidden);
        const i = list.findIndex((o) => o.id === s.sel[0]);
        const next = i < 0 ? (e.shiftKey ? list.length - 1 : 0) : i + (e.shiftKey ? -1 : 1);
        const o = list[next];
        // Past the last object, Tab leaves the label as usual.
        if (o) return run(() => select([o.id]));
      }
      if (is("t")) return run(addText);
      if (is("b")) return run(() => addCode("code128"));
      if (is("q")) return run(() => addCode("qr"));
      if (is("r")) return run(() => addShape("rect"));
      if (is("l")) return run(() => addShape("line"));
      if (is("s")) return run(addSymbol);
      if (is("p")) return run(addPicture);
    };
    const onPaste = (e: ClipboardEvent) => {
      if (useApp.getState().dialog || (e.target as HTMLElement).closest("input,textarea")) return;
      const file = [...(e.clipboardData?.files ?? [])].find((f) => f.type.startsWith("image/"));
      if (file) takePicture(async () => ipc.pasteAsset(new Uint8Array(await file.arrayBuffer())));
      else paste();
    };
    window.addEventListener("keydown", key);
    window.addEventListener("paste", onPaste);
    const drop = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type !== "drop") return;
      for (const p of e.payload.paths) if (/\.(png|jpe?g|webp|bmp|gif)$/i.test(p)) takePicture(() => ipc.addAsset(p));
    });
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("paste", onPaste);
      drop.then((f) => f());
      save();
    };
  }, []);
}

export function DesignScreen() {
  useKeys();
  useSymbols();
  const { design, past, future, state, scale, zoom, label } = useEditor();
  const flags = useApp((s) => s.settings);
  if (!design) return null;
  const stops = label?.issues.filter((i) => i.level === "stop").length ?? 0;
  const cares = (label?.issues.length ?? 0) - stops;
  const lists = flags.lists !== "off";
  const flag = (k: string, on: boolean) => setting(k, on ? "on" : "off");
  const tool = { side: "right" as const, size: 34, glyph: 20 };
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-11 shrink-0 items-center gap-1 border-b border-line px-2">
        <IconButton
          icon={IconArrowLeft}
          label="Back to all labels"
          onClick={() => {
            closeDesign();
            go("labels");
          }}
        />
        <input
          aria-label="Name of this label"
          value={design.name}
          spellCheck={false}
          onFocus={settle}
          onChange={(e) => change((d) => ({ ...d, name: e.target.value }), "name")}
          onKeyDown={(e) => (e.key === "Enter" || e.key === "Escape") && e.currentTarget.blur()}
          className="press h-[30px] w-52 min-w-24 shrink truncate rounded border border-transparent bg-transparent px-2 text-[18px]/6 hover:border-line-2 focus:border-ink focus:bg-field focus:outline-none"
        />
        <span role="status" className={clsx("w-16 shrink-0 text-sm", state === "failed" ? "font-medium text-stop" : "text-ink-2")}>
          {state === "failed" ? "Not saved" : state === "saved" ? "Saved" : "Saving"}
        </span>
        <span className="mx-1 h-5 w-px bg-line" />
        <IconButton icon={IconArrowBackUp} label="Undo" keys="Ctrl Z" disabled={!past.length} onClick={undo} />
        <IconButton icon={IconArrowForwardUp} label="Redo" keys="Ctrl Y" disabled={!future.length} onClick={redo} />
        <span className="mx-1 h-5 w-px bg-line" />
        <IconButton icon={IconMinus} label="Smaller view" keys="Ctrl −" onClick={() => zoomBy(0.8)} />
        <Tip label="Show at real size">
          <button
            type="button"
            onClick={() => useEditor.setState({ zoom: FULL })}
            className="num h-[30px] w-12 rounded text-center hover:bg-hover active:bg-press"
          >
            {Math.round((scale / FULL) * 100)}%
          </button>
        </Tip>
        <IconButton icon={IconPlus} label="Larger view" keys="Ctrl +" onClick={() => zoomBy(1.25)} />
        <IconButton
          icon={IconZoomScan}
          label="Fit the window"
          keys="Ctrl 0"
          on={zoom === null}
          onClick={() => useEditor.setState({ zoom: null })}
        />
        <span className="mx-1 h-5 w-px bg-line max-[1100px]:hidden" />
        <div className="flex max-[1100px]:hidden">
          <IconButton icon={IconRuler2} label="Rulers" on={flags.rulers !== "off"} onClick={() => flag("rulers", flags.rulers === "off")} />
          <IconButton icon={IconGrid4x4} label="Grid" on={flags.grid === "on"} onClick={() => flag("grid", flags.grid !== "on")} />
          <IconButton
            icon={IconMagnet}
            label="Snap to edges and middles"
            on={flags.snap !== "off"}
            onClick={() => flag("snap", flags.snap === "off")}
          />
          <IconButton icon={IconLayersIntersect} label="Layers" on={lists} onClick={() => flag("lists", !lists)} />
        </div>
        <span className="flex-1" />
        <Tip label={stops ? "Something will not print right" : cares ? "Worth a look before printing" : "Nothing wrong with this label"}>
          <button
            type="button"
            onClick={() => select([])}
            data-checks={`${stops},${cares}`}
            className="press flex h-[30px] items-center gap-1.5 rounded px-2 text-[15px] hover:bg-hover active:bg-press"
          >
            {stops ? (
              <IconCircleX size={18} className="text-stop" />
            ) : cares ? (
              <IconAlertTriangle size={18} />
            ) : (
              <IconCheck size={18} className="text-good" />
            )}
            <span className="max-[1180px]:hidden">{stops || cares ? `${stops + cares} to check` : "All good"}</span>
          </button>
        </Tip>
        <Menu
          align="end"
          items={() => [
            { label: "Save as PDF", run: () => exportLabel("pdf") },
            { label: "Save as PNG pictures", run: () => exportLabel("png") },
            { label: "Show ZPL code", run: () => exportLabel("zpl") },
            { label: "Show TSPL code", run: () => exportLabel("tspl") },
            "-",
            { label: "Save a copy to share", run: () => exportLabel("file") },
            "-",
            { label: flags.rulers === "off" ? "Show rulers" : "Hide rulers", run: () => flag("rulers", flags.rulers === "off") },
            { label: flags.grid === "on" ? "Hide grid" : "Show grid", run: () => flag("grid", flags.grid !== "on") },
            { label: flags.snap === "off" ? "Turn snapping on" : "Turn snapping off", run: () => flag("snap", flags.snap === "off") },
            { label: lists ? "Hide layers" : "Show layers", run: () => flag("lists", !lists) },
          ]}
        >
          <button
            type="button"
            aria-label="More for this label"
            className="grid size-[30px] place-items-center rounded hover:bg-hover active:bg-press data-popup-open:bg-press"
          >
            <IconDots size={18} />
          </button>
        </Menu>
        <Button tone="main" icon={IconPrinter} onClick={() => openPrint(design.id)}>
          Print
        </Button>
      </div>
      <div className="flex min-h-0 flex-1">
        <div
          role="toolbar"
          aria-label="Add to the label"
          aria-orientation="vertical"
          className="flex w-11 shrink-0 flex-col items-center gap-0.5 border-r border-line py-1.5"
        >
          <IconButton {...tool} icon={IconTypography} label="Text" keys="T" onClick={addText} />
          <Menu items={codeEntries}>
            <button
              type="button"
              aria-label="Barcode"
              title="Barcode"
              className="grid size-[34px] place-items-center rounded hover:bg-hover active:bg-press data-popup-open:bg-press"
            >
              <IconBarcode size={20} stroke={1.75} />
            </button>
          </Menu>
          <Menu
            items={(Object.keys(FIGURES) as Figure[]).map((k) => ({
              label: FIGURES[k],
              keys: k === "rect" ? "R" : k === "line" ? "L" : undefined,
              run: () => addShape(k),
            }))}
          >
            <button
              type="button"
              aria-label="Shape"
              title="Shape"
              className="grid size-[34px] place-items-center rounded hover:bg-hover active:bg-press data-popup-open:bg-press"
            >
              <IconShape size={20} stroke={1.75} />
            </button>
          </Menu>
          <IconButton {...tool} icon={IconMoodSmile} label="Symbol" keys="S" onClick={addSymbol} />
          <IconButton {...tool} icon={IconPhoto} label="Picture" keys="P" onClick={addPicture} />
        </div>
        {lists && (
          <aside aria-label="Layers" className="flex w-[196px] shrink-0 flex-col border-r border-line">
            <h2 className="press px-3 pt-2.5 pb-1 text-[15px]">Layers</h2>
            <Layers />
          </aside>
        )}
        <Canvas />
        <aside aria-label="Settings of what is selected" className="flex w-[284px] shrink-0 flex-col border-l border-line">
          <Inspector />
        </aside>
      </div>
      <RollStrip />
    </div>
  );
}
