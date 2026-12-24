// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconPin, IconPinFilled, IconPrinter, IconSearch } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { getCurrentWindow } from "@tauri-apps/api/window";
import clsx from "clsx";
import { useDeferredValue, useEffect, useRef, useState } from "react";
import { again, useDesigns, usePrinters, useTables } from "@/app/query";
import { fail, setting, useApp } from "@/app/store";
import { fitted, LabelView } from "@/components/LabelView";
import { Button, Choice, fieldClass, Stepper } from "@/components/ui/controls";
import { type Design, ipc, type Line, type Table } from "@/lib/ipc";
import { plural, printJob } from "../library/actions";
import { plainFor } from "../print/paper";
import { Mark, MessageLine, WindowButtons } from "../shell/Shell";

const win = getCurrentWindow();
/** What a person would call this row: the column that sounds most like a name. */
export function titleColumn(columns: string[]): number {
  const by = (re: RegExp) => columns.findIndex((c) => re.test(c));
  for (const re of [/^(product|item|article)?\s*name$/i, /name|title|product|bezeichnung|nom\b/i]) if (by(re) >= 0) return by(re);
  return 0;
}

export function QuickWindow() {
  const tables = useTables().data;
  const designs = useDesigns().data?.map((d) => d.design) ?? [];
  const settings = useApp((s) => s.settings);
  const job = useApp((s) => s.job);
  const printers = usePrinters().data?.list ?? [];
  const [find, setFind] = useState("");
  const words = useDeferredValue(find);
  const [at, setAt] = useState(0);
  const [n, setN] = useState(1);
  const pinned = settings.quickTop === "on";
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);

  // Tables that some label uses come first: those are the products.
  const useful = (tables ?? []).filter((t) => designs.some((d) => d.table === t.id));
  const table = useful.find((t) => t.id === settings.table) ?? useful[0];
  const found = useQuery({
    queryKey: ["lines", "quick", table?.id, words],
    queryFn: () => ipc.lines((table as Table).id, words, null, 0, 100),
    enabled: !!table,
    placeholderData: (p) => p,
  });
  const lines = found.data?.lines ?? [];
  const line = lines[Math.min(at, lines.length - 1)];
  const usual = (l?: Line) =>
    designs.find((d) => d.id === l?.design) ??
    designs.find((d) => d.id === settings.quickDesign && d.table === table?.id) ??
    designs.find((d) => d.table === table?.id);
  const design = usual(line);
  const printer = printers.find((p) => p.id === (settings.quickPrinter ?? settings.printer)) ?? printers[0];

  useEffect(() => {
    win.setAlwaysOnTop(pinned).catch(fail);
  }, [pinned]);
  useEffect(() => {
    search.current?.focus();
    const f = win.onFocusChanged(({ payload }) => {
      if (!payload) return;
      for (const k of ["designs", "tables", "lines", "printers"]) again(k);
      search.current?.select();
    });
    return () => void f.then((x) => x());
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another product starts with one label
  useEffect(() => setN(1), [line?.id]);
  const move = (k: number) => {
    const to = Math.max(0, Math.min(lines.length - 1, at + k));
    setAt(to);
    list.current?.children[to]?.scrollIntoView({ block: "nearest" });
  };
  const print = async () => {
    if (!design || !printer || !table || !line || job) return;
    await printJob(
      {
        design,
        rows: { type: "some", table: table.id, ids: [line.id] },
        copies: { type: "same", n },
        printer: printer.id,
        start: 0,
        plain: plainFor(printer, settings.roll),
        skipBad: false,
      },
      printer,
    );
    search.current?.focus();
    search.current?.select();
  };
  const name = table ? titleColumn(table.columns) : 0;
  return (
    <div className="flex h-full flex-col">
      <header data-tauri-drag-region className="on-bar flex h-[38px] shrink-0 items-center bg-bar pl-3 text-on-bar">
        <Mark size={16} />
        <span data-tauri-drag-region className="stencil ml-2 flex-1 text-[19px]">
          Quick print
        </span>
        <button
          type="button"
          aria-label="Keep on top"
          aria-pressed={pinned}
          title="Keep on top"
          onClick={() => setting("quickTop", pinned ? "off" : "on")}
          className={clsx("mr-1 grid size-[30px] place-items-center rounded hover:bg-bar-2", pinned && "text-tape")}
        >
          {pinned ? <IconPinFilled size={16} /> : <IconPin size={16} />}
        </button>
        <WindowButtons small />
      </header>
      {tables && !table ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-3 p-8 text-center">
          <p className="press text-xl">No products yet</p>
          <p className="text-ink-2">Quick print needs a label that takes its records from a table. Set one up in the main window.</p>
          <Button tone="main" onClick={() => ipc.openMain()}>
            Open Tagpress
          </Button>
        </div>
      ) : (
        <>
          <div className="flex shrink-0 gap-2 border-b border-line p-3">
            <div className="relative flex-1">
              <IconSearch size={17} className="pointer-events-none absolute top-2.5 left-2.5 text-ink-2" />
              <input
                ref={search}
                aria-label="Find a product"
                placeholder="Find a product, or scan its code"
                value={find}
                onChange={(e) => {
                  setFind(e.target.value);
                  setAt(0);
                }}
                onKeyDown={(e) => {
                  if (e.key === "ArrowDown") move(1);
                  else if (e.key === "ArrowUp") move(-1);
                  else if (e.key === "Enter")
                    document.querySelector<HTMLInputElement>("[aria-label='How many']input, [aria-label='How many'] input")?.focus();
                  else return;
                  e.preventDefault();
                }}
                className={clsx(fieldClass, "h-9 pl-8 text-lg")}
              />
            </div>
            {useful.length > 1 && (
              <div className="w-32 self-center">
                <Choice
                  bare
                  label="Table"
                  value={table?.id ?? null}
                  options={useful.map((t) => ({ value: t.id, label: t.name }))}
                  onValue={(t) => {
                    setting("table", t);
                    setAt(0);
                  }}
                />
              </div>
            )}
          </div>
          <ul ref={list} aria-label="Products" className="min-h-0 flex-1 overflow-auto bg-field p-1.5">
            {lines.map((l, i) => {
              const on = l.id === line?.id;
              const more = l.cells
                .filter((c, k) => k !== name && c && c.length < 26)
                .slice(0, 3)
                .join(" · ");
              return (
                <li key={l.id}>
                  <button
                    type="button"
                    aria-current={on}
                    onClick={() => setAt(i)}
                    className={clsx(
                      "flex h-11 w-full flex-col justify-center rounded px-2.5 text-left",
                      on ? "bg-tape text-on-tape" : "hover:bg-hover",
                    )}
                  >
                    <span className="press w-full truncate text-[17px]/6 leading-tight">{l.cells[name] || "No name"}</span>
                    <span className={clsx("num w-full truncate text-sm leading-tight", !on && "text-ink-2")}>{more}</span>
                  </button>
                </li>
              );
            })}
            {found.data && !lines.length && (
              <li className="p-4 text-ink-2">{words ? `Nothing matches “${words}”.` : "This table is empty."}</li>
            )}
          </ul>
          <div className="bench flex h-[150px] shrink-0 items-center justify-center p-3">
            {design && line && <Look design={design} id={line.id} />}
          </div>
          <div className="flex shrink-0 flex-col gap-3 border-t border-line p-3">
            <div className="grid grid-cols-2 gap-2">
              <Choice
                label="Label"
                value={design?.id ?? null}
                options={designs.filter((d) => d.table === table?.id).map((d) => ({ value: d.id, label: d.name }))}
                onValue={(id) => {
                  setting("quickDesign", id);
                  if (line?.design) ipc.setLineDesign([line.id], id).then(() => again("lines"), fail);
                }}
              />
              <Choice
                label="Printer"
                value={printer?.id ?? null}
                options={printers.map((p) => ({ value: p.id, label: p.name }))}
                onValue={(id) => setting("quickPrinter", id)}
              />
            </div>
            {/* Enter in the number prints. */}
            <div className="flex gap-2" onKeyUp={(e) => e.key === "Enter" && (e.target as HTMLElement).tagName === "INPUT" && print()}>
              <Stepper big label="How many" value={n} onValue={setN} max={10000} />
              <Button
                tone="main"
                big
                icon={IconPrinter}
                className="h-12 flex-1"
                disabled={!design || !printer || !line || !!job}
                onClick={print}
              >
                Print {n > 1 ? plural(n, "label") : ""}
              </Button>
            </div>
          </div>
          <MessageLine />
        </>
      )}
    </div>
  );
}
function Look({ design, id }: { design: Design; id: number }) {
  const q = useQuery({
    queryKey: ["quickLook", design, id],
    queryFn: () => ipc.render({ design, ids: [id] }),
    placeholderData: (p) => p,
    gcTime: 3000,
    staleTime: 0,
  });
  const f = fitted(design.stock.w, design.stock.h, 340, 122, 5);
  const l = q.data?.[0];
  return l ? <LabelView label={l} paper={design.paper} width={f.width} title="The label that will print" /> : null;
}
