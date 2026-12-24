// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import {
  IconArrowBackUp,
  IconClipboardPlus,
  IconColumns3,
  IconDots,
  IconFileImport,
  IconPlus,
  IconPrinter,
  IconRefresh,
  IconRowInsertBottom,
  IconSearch,
  IconSortAscending,
  IconSortDescending,
  IconTable,
  IconTrash,
} from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import clsx from "clsx";
import { useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { create } from "zustand";
import { again, queries, useCounters, useDesigns, useTables } from "@/app/query";
import { fail, openDialog, say, setting, useApp } from "@/app/store";
import { Button, Check, Choice, fieldClass, IconButton } from "@/components/ui/controls";
import { type Entry, Menu } from "@/components/ui/overlays";
import { ipc, type Line, type Sort, type Table } from "@/lib/ipc";
import { open, save as saveAs } from "@/lib/pick";
import { draw, loadRows } from "../designer/editor";
import { fileName, openPrint, plural } from "../library/actions";
import { Center } from "../library/LibraryScreen";

export const SHEETS = ["csv", "tsv", "txt", "xlsx", "xlsm", "xls", "xlsb", "ods"];
export async function importFile() {
  const path = await open({ title: "Import a table", filters: [{ name: "Tables", extensions: SHEETS }] });
  if (typeof path === "string") openDialog({ kind: "import", path });
}
/** Everything that shows records follows a change. */
export function tableChanged() {
  again("tables");
  again("lines");
  again("ids");
  again("thumbs");
  again("strip");
  loadRows().then(draw);
}

export function RecordsScreen() {
  const { data, isPending } = useTables();
  const wanted = useApp((s) => s.settings.table);
  const table = data?.find((t) => t.id === wanted) ?? data?.[0];
  useEffect(() => {
    const drop = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload.type === "drop" ? e.payload.paths.find((p) => SHEETS.some((x) => p.toLowerCase().endsWith(`.${x}`))) : undefined;
      if (p) openDialog({ kind: "import", path: p });
    });
    return () => void drop.then((f) => f());
  }, []);
  if (isPending) return <div className="flex-1" />;
  if (!table)
    return (
      <Center
        title="No records yet"
        text="Bring in a list of products from Excel or a CSV file, paste cells from a spreadsheet, or type them here. Each row becomes a label."
      >
        <Button tone="main" icon={IconFileImport} onClick={importFile}>
          Import a file
        </Button>
        <Button icon={IconClipboardPlus} onClick={() => openDialog({ kind: "paste" })}>
          Paste cells
        </Button>
        <Button icon={IconPlus} onClick={() => openDialog({ kind: "newTable" })}>
          Type them
        </Button>
      </Center>
    );
  return (
    <div className="flex min-h-0 flex-1">
      <aside className="flex w-[212px] shrink-0 flex-col border-r border-line">
        <div className="flex h-11 items-center justify-between pr-1.5 pl-3">
          <h2 className="press text-[17px]/6">Tables</h2>
          <Menu
            align="end"
            items={[
              { label: "Import a file", icon: IconFileImport, run: importFile },
              { label: "Paste cells", icon: IconClipboardPlus, run: () => openDialog({ kind: "paste" }) },
              { label: "New empty table", icon: IconPlus, run: () => openDialog({ kind: "newTable" }) },
            ]}
          >
            <button
              type="button"
              aria-label="Add a table"
              className="grid size-[30px] place-items-center rounded hover:bg-hover active:bg-press data-popup-open:bg-press"
            >
              <IconPlus size={18} />
            </button>
          </Menu>
        </div>
        <ul className="min-h-0 flex-1 overflow-auto px-1.5">
          {data?.map((t) => (
            <li key={t.id}>
              <button
                type="button"
                aria-current={t.id === table.id}
                onClick={() => setting("table", t.id)}
                className={clsx(
                  "flex h-[30px] w-full items-center gap-2 rounded px-2 text-left",
                  t.id === table.id ? "bg-tape text-on-tape" : "hover:bg-hover active:bg-press",
                )}
              >
                <IconTable size={16} className="shrink-0" />
                <span className="flex-1 truncate">{t.name}</span>
                <span className="num text-sm opacity-80">{t.rows.toLocaleString("en")}</span>
              </button>
            </li>
          ))}
        </ul>
        <Counters />
      </aside>
      <Grid key={table.id} table={table} />
    </div>
  );
}

function Counters() {
  const list = useCounters().data ?? [];
  return (
    <div className="border-t border-line p-3">
      <div className="flex items-center justify-between">
        <h3 className="press text-[15px]">Counters</h3>
        <Button tone="quiet" className="-mr-2 h-7 px-2" onClick={() => openDialog({ kind: "counters" })}>
          {list.length ? "Change" : "Add"}
        </Button>
      </div>
      {list.length ? (
        <ul className="mt-1 max-h-32 overflow-auto">
          {list.map((c) => (
            <li key={c.name} className="flex justify-between gap-2">
              <span className="truncate">{c.name}</span>
              <span className="num text-ink-2">next {String(Math.abs(c.next)).padStart(c.width, "0")}</span>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-sm text-ink-2">Numbers that go up with every label, for batches and assets.</p>
      )}
    </div>
  );
}

const PAGE = 100;
const ROW = 30;
type Edit = { undo: () => Promise<unknown>; title: string };
/** Kept for each table while the program runs, so a look at another screen does not cost you your way back. */
const useEdits = create<Record<string, Edit[]>>(() => ({}));
const NONE: Edit[] = [];

function Grid({ table }: { table: Table }) {
  const [find, setFind] = useState("");
  const words = useDeferredValue(find);
  const [sort, setSort] = useState<Sort>(null);
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const [cell, setCell] = useState<{ r: number; c: number } | null>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const undo = useEdits((s) => s[table.id] ?? NONE);
  const setUndo = (f: (u: Edit[]) => Edit[]) => useEdits.setState((s) => ({ [table.id]: f(s[table.id] ?? NONE) }));
  const [busy, setBusy] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const designs = useDesigns().data ?? [];
  const mine = designs.filter((d) => d.design.table === table.id);
  const n = table.columns.length;

  const ids = useQuery({
    queryKey: ["ids", table.id, words, sort],
    queryFn: () => ipc.lineIds(table.id, words, sort),
    placeholderData: (p) => p,
  });
  const total = ids.data?.length ?? 0;
  const rows = useVirtualizer({ count: total, getScrollElement: () => box.current, estimateSize: () => ROW, overscan: 12 });
  const shown = rows.getVirtualItems();
  const pages = [...new Set(shown.map((v) => Math.floor(v.index / PAGE)))];
  const parts = useQuery({
    queryKey: ["lines", table.id, words, sort, pages.join()],
    queryFn: async () => {
      const out = new Map<number, Line>();
      for (const p of pages)
        (await ipc.lines(table.id, words, sort, p * PAGE, PAGE)).lines.forEach((l, i) => void out.set(p * PAGE + i, l));
      return out;
    },
    enabled: pages.length > 0,
    placeholderData: (p) => p,
  });
  const line = (r: number) => parts.data?.get(r);

  const widths = useMemo(() => table.columns.map((c) => Math.min(300, Math.max(90, c.length * 9 + 40))), [table.columns]);
  // Wide text gets room from the first rows seen.
  const sample = [...(parts.data?.values() ?? [])].slice(0, 30);
  const fit = widths.map((w, i) => Math.min(320, Math.max(w, ...sample.map((l) => Math.min(320, (l.cells[i]?.length ?? 0) * 7.4 + 22)))));
  const cols = `36px 52px ${fit.map((w) => `${Math.round(w)}px`).join(" ")} 170px`;

  const did = (title: string, back: () => Promise<unknown>) => setUndo((u) => [...u.slice(-49), { title, undo: back }]);
  const run = async (f: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await f();
      tableChanged();
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };
  const takeBack = () => {
    const last = undo.at(-1);
    if (!last) return;
    setUndo((u) => u.slice(0, -1));
    run(last.undo);
  };
  const write = (l: Line, c: number, value: string) => {
    const old = l.cells[c] ?? "";
    if (old === value) return;
    l.cells[c] = value;
    did("cell", () => ipc.setCell(l.id, c, old));
    run(() => ipc.setCell(l.id, c, value));
  };
  const addRow = () =>
    run(async () => {
      const [id] = await ipc.addLines(table.id, [{ cells: Array(n).fill("") }]);
      did("new row", () => ipc.deleteLines([id as number]));
      setFind("");
      setSort(null);
      await queries.invalidateQueries({ queryKey: ["ids"] });
      setTimeout(() => {
        rows.scrollToIndex(table.rows, { align: "end" });
        setCell({ r: table.rows, c: 0 });
        setDraft("");
      }, 80);
    });
  const removeRows = () =>
    run(async () => {
      const gone = await ipc.deleteLines([...picked]);
      setPicked(new Set());
      const back = () => ipc.addLines(table.id, gone);
      did("deleted rows", back);
      say({ tone: "info", title: `Deleted ${plural(gone.length, "row")}.`, action: { label: "Undo", run: () => run(back) } });
    });
  const pasteCells = async (text: string, at: { r: number; c: number }) => {
    const s = await ipc.cellsFromText(text, false);
    const old: [number, number, string][] = [];
    for (const [i, r] of s.rows.entries()) {
      const l = line(at.r + i);
      if (!l) break;
      for (const [k, v] of r.entries()) {
        if (at.c + k >= n) break;
        old.push([l.id, at.c + k, l.cells[at.c + k] ?? ""]);
        await ipc.setCell(l.id, at.c + k, v);
      }
    }
    did("pasted cells", async () => {
      for (const o of old) await ipc.setCell(...o);
    });
  };

  const focusGrid = () => box.current?.focus({ preventScroll: true });
  const go = (r: number, c: number) => {
    const [nr, nc] = [Math.max(0, Math.min(total - 1, r)), Math.max(0, Math.min(n - 1, c))];
    setCell({ r: nr, c: nc });
    rows.scrollToIndex(nr);
  };
  const commit = (dr: number, dc: number) => {
    const l = cell && line(cell.r);
    if (cell && l && draft !== null) write(l, cell.c, draft);
    setDraft(null);
    if (cell) go(cell.r + dr, cell.c + dc);
    focusGrid();
  };
  const key = (e: React.KeyboardEvent) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      return takeBack();
    }
    if (!cell || draft !== null) return;
    const step: Record<string, [number, number]> = {
      ArrowUp: [-1, 0],
      ArrowDown: [1, 0],
      ArrowLeft: [0, -1],
      ArrowRight: [0, 1],
      Tab: [0, e.shiftKey ? -1 : 1],
      PageDown: [15, 0],
      PageUp: [-15, 0],
      Home: [0, -n],
      End: [0, n],
    };
    const s = step[e.key];
    const l = line(cell.r);
    if (s) {
      e.preventDefault();
      go(cell.r + s[0], cell.c + s[1]);
    } else if (e.key === "Enter" || e.key === "F2") {
      e.preventDefault();
      setDraft(l?.cells[cell.c] ?? "");
    } else if (e.key === "Delete" && l) write(l, cell.c, "");
    else if (e.key === " " && l) {
      e.preventDefault();
      pick(l.id);
    } else if (e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      setDraft(e.key);
    }
  };
  const pick = (id: number) =>
    setPicked((p) => {
      const q = new Set(p);
      if (!q.delete(id)) q.add(id);
      return q;
    });
  const more: Entry[] = [
    { label: "Columns", icon: IconColumns3, run: () => openDialog({ kind: "columns", table: table.id }) },
    {
      label: "Rename table",
      run: () =>
        openDialog({
          kind: "name",
          title: "Rename this table",
          label: "Name",
          value: table.name,
          yes: "Rename",
          run: (v) => run(() => ipc.renameTable(table.id, v)),
        }),
    },
    {
      label: "Save as CSV",
      run: async () => {
        const path = await saveAs({ defaultPath: `${fileName(table.name)}.csv`, filters: [{ name: "CSV", extensions: ["csv"] }] });
        if (path) ipc.exportTable(table.id, path).then(() => say({ tone: "ok", title: `Saved ${table.name} as CSV.` }), fail);
      },
    },
    "-",
    {
      label: "Delete table",
      danger: true,
      run: () =>
        run(async () => {
          await ipc.deleteTable(table.id);
          say({
            tone: "info",
            title: `Deleted ${table.name}.`,
            body: mine.length ? `${plural(mine.length, "label")} used it.` : undefined,
            action: { label: "Undo", run: () => run(() => ipc.restoreTable(table.id)) },
          });
        }),
    },
  ];
  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <div className="flex h-11 shrink-0 items-center gap-1.5 border-b border-line px-3">
        <h1 className="press min-w-0 truncate text-[20px]/7">{table.name}</h1>
        {table.source && (
          <IconButton
            icon={IconRefresh}
            label={`Read ${table.source.path.split(/[\\/]/).pop()} again`}
            disabled={busy}
            onClick={() =>
              run(async () => {
                const t = await ipc.refreshTable(table.id);
                setUndo(() => []);
                say({ tone: "ok", title: `Read the file again: ${plural(t.rows, "row")}.` });
              })
            }
          />
        )}
        <span className="flex-1" />
        <div className="relative w-52 min-w-24 shrink">
          <IconSearch size={16} className="pointer-events-none absolute top-[7px] left-2 text-ink-2" />
          <input
            aria-label="Find in this table"
            placeholder="Find"
            data-find
            value={find}
            onChange={(e) => setFind(e.target.value)}
            className={clsx(fieldClass, "pl-8")}
          />
        </div>
        <IconButton
          icon={IconArrowBackUp}
          label={undo.length ? `Undo ${undo.at(-1)?.title}` : "Undo"}
          keys="Ctrl Z"
          disabled={!undo.length}
          onClick={takeBack}
        />
        <IconButton icon={IconRowInsertBottom} label="Add a row" onClick={addRow} />
        <Menu items={more} align="end">
          <button
            type="button"
            aria-label="More for this table"
            className="grid size-[30px] place-items-center rounded hover:bg-hover active:bg-press data-popup-open:bg-press"
          >
            <IconDots size={18} />
          </button>
        </Menu>
        <Button
          tone={picked.size ? "main" : "plain"}
          icon={IconPrinter}
          disabled={!table.rows}
          onClick={() => openPrint(mine[0]?.design.id, picked.size ? (ids.data ?? []).filter((i) => picked.has(i)) : undefined)}
        >
          {picked.size ? `Print ${picked.size}` : "Print all"}
        </Button>
      </div>
      {picked.size > 0 && (
        <div className="flex h-9 shrink-0 items-center gap-2 border-b border-line bg-hover px-3">
          <span className="num font-medium">{plural(picked.size, "row")} picked</span>
          <span className="flex-1" />
          <span className="text-sm text-ink-2">Usual label</span>
          <div className="w-44">
            <Choice
              bare
              label="Usual label for the picked rows"
              value={null}
              placeholder="Set for all"
              options={[{ value: "-", label: "None" }, ...designs.map((d) => ({ value: d.design.id, label: d.design.name }))]}
              onValue={(v) => run(() => ipc.setLineDesign([...picked], v === "-" ? null : v))}
            />
          </div>
          <Button tone="quiet" icon={IconTrash} onClick={removeRows}>
            Delete
          </Button>
          <Button tone="quiet" onClick={() => setPicked(new Set())}>
            Clear
          </Button>
        </div>
      )}
      <div
        ref={box}
        role="grid"
        aria-label={table.name}
        aria-rowcount={total + 1}
        aria-colcount={table.columns.length + 3}
        aria-activedescendant={cell ? `cell-${cell.r}-${cell.c}` : undefined}
        tabIndex={0}
        onKeyDown={key}
        onFocus={(e) => e.target === e.currentTarget && total > 0 && setCell((c) => c ?? { r: 0, c: 0 })}
        onCopy={(e) => {
          const v = cell && draft === null ? line(cell.r)?.cells[cell.c] : undefined;
          if (v === undefined) return;
          e.preventDefault();
          e.clipboardData.setData("text/plain", v);
        }}
        onPaste={(e) => {
          if (!cell || draft !== null) return;
          e.preventDefault();
          const at = cell;
          const text = e.clipboardData.getData("text/plain");
          run(() => pasteCells(text, at));
        }}
        className="relative min-h-0 flex-1 overflow-auto bg-field outline-none"
      >
        <div className="w-max min-w-full">
          <div
            role="row"
            tabIndex={-1}
            className="press sticky top-0 z-10 grid h-8 items-stretch border-b border-line-2 bg-card text-[15px]"
            style={{ gridTemplateColumns: cols }}
          >
            <div role="columnheader" tabIndex={-1} className="grid place-items-center">
              <Check
                label="Pick every row"
                value={total > 0 && picked.size === total}
                some={picked.size > 0}
                onValue={(v) => setPicked(new Set(v ? ids.data : []))}
              />
            </div>
            <div role="columnheader" tabIndex={-1} aria-label="Row number" className="flex items-center justify-end pr-3 text-ink-2">
              #
            </div>
            {table.columns.map((c, i) => (
              <button
                key={c}
                type="button"
                role="columnheader"
                aria-sort={sort?.[0] === i ? (sort[1] ? "descending" : "ascending") : "none"}
                onClick={() => setSort(sort?.[0] !== i ? [i, false] : sort[1] ? null : [i, true])}
                className="flex min-w-0 items-center gap-1 border-l border-line px-2 text-left hover:bg-hover active:bg-press"
              >
                <span className="truncate">{c}</span>
                {sort?.[0] === i && (sort[1] ? <IconSortDescending size={15} /> : <IconSortAscending size={15} />)}
              </button>
            ))}
            <div role="columnheader" tabIndex={-1} className="flex items-center border-l border-line px-2 text-ink-2">
              Usual label
            </div>
          </div>
          <div className="relative" style={{ height: rows.getTotalSize() }}>
            {shown.map((v) => {
              const l = line(v.index);
              const on = l && picked.has(l.id);
              return (
                <div
                  key={v.key}
                  role="row"
                  tabIndex={-1}
                  aria-rowindex={v.index + 2}
                  className={clsx("absolute left-0 grid w-full border-b border-line", on && "bg-tape/25")}
                  style={{ gridTemplateColumns: cols, height: ROW, transform: `translateY(${v.start}px)` }}
                >
                  <div role="gridcell" tabIndex={-1} className="grid place-items-center">
                    {l && <Check label={`Pick row ${v.index + 1}`} value={!!on} onValue={() => pick(l.id)} />}
                  </div>
                  <div role="rowheader" tabIndex={-1} className="num flex items-center justify-end pr-3 text-sm text-ink-2">
                    {v.index + 1}
                  </div>
                  {table.columns.map((c, i) => {
                    const here = cell?.r === v.index && cell.c === i;
                    return (
                      <div
                        key={c}
                        role="gridcell"
                        id={`cell-${v.index}-${i}`}
                        aria-colindex={i + 3}
                        aria-selected={here}
                        tabIndex={-1}
                        onPointerDown={(e) => {
                          if (here && draft !== null) return;
                          if (draft !== null) commit(0, 0);
                          e.preventDefault();
                          setCell({ r: v.index, c: i });
                          focusGrid();
                        }}
                        onDoubleClick={() => l && setDraft(l.cells[i] ?? "")}
                        className={clsx(
                          "num relative flex min-w-0 items-center border-l border-line px-2",
                          here && "outline-2 -outline-offset-1 outline-ink",
                        )}
                      >
                        {here && draft !== null ? (
                          <input
                            aria-label={`${c}, row ${v.index + 1}`}
                            // biome-ignore lint/a11y/noAutofocus: opened by typing in the cell
                            autoFocus
                            value={draft}
                            spellCheck={false}
                            onChange={(e) => setDraft(e.target.value)}
                            onBlur={() => {
                              if (l && draft !== null) write(l, i, draft);
                              setDraft(null);
                            }}
                            onKeyDown={(e) => {
                              e.stopPropagation();
                              if (e.key === "Enter") commit(e.shiftKey ? -1 : 1, 0);
                              else if (e.key === "Tab") {
                                e.preventDefault();
                                commit(0, e.shiftKey ? -1 : 1);
                              } else if (e.key === "Escape") {
                                setDraft(null);
                                focusGrid();
                              }
                            }}
                            className="absolute inset-0 w-full bg-field px-2 outline-none"
                          />
                        ) : (
                          <span className="truncate">{l?.cells[i]}</span>
                        )}
                      </div>
                    );
                  })}
                  <div role="gridcell" tabIndex={-1} className="flex min-w-0 items-center border-l border-line px-2 text-ink-2">
                    <span className="truncate">{l?.design ? (designs.find((d) => d.design.id === l.design)?.design.name ?? "") : ""}</span>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
        {!total && !ids.isPending && (
          <div className="sticky left-0 p-8 text-center text-ink-2">
            {words ? (
              <>
                Nothing here matches “{words}”.{" "}
                <button type="button" className="font-medium text-ink underline underline-offset-2" onClick={() => setFind("")}>
                  Show all rows
                </button>
              </>
            ) : (
              <Button icon={IconPlus} onClick={addRow}>
                Add the first row
              </Button>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
