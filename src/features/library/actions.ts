// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { again, queries } from "@/app/query";
import { fail, go, openDialog, runJob, say, setting, units, useApp } from "@/app/store";
import { type Copies, type Design, ipc, isAppError, type Printed, type Printer, type Queue, type Request, type Rows } from "@/lib/ipc";
import { open, save as saveAs } from "@/lib/pick";
import { closeDesign, openDesign, save, useEditor } from "../designer/editor";
import { PAPERS, readPapers } from "../print/paper";

export const plural = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString("en")} ${n === 1 ? one : many}`;
export const fileName = (s: string) =>
  s
    .replace(/[<>:"/\\|?*]/g, " ")
    .replace(/\s+/g, " ")
    .trim() || "Label";

export function newLabel() {
  openDialog({
    kind: "size",
    stock: null,
    name: "",
    done: async (stock, name) => {
      const thermal = stock.media.type === "roll";
      try {
        const d = await ipc.saveDesign({
          id: "",
          name: name || "Untitled label",
          stock,
          dpi: thermal ? 203 : 600,
          mono: thermal,
          paper: "#ffffff",
          objects: [],
          table: null,
        });
        again("designs");
        openDesign(d);
      } catch (e) {
        fail(e);
      }
    },
  });
}
export async function takeStarter(id: string) {
  try {
    const d = await ipc.takeStarter(id);
    again("designs");
    again("tables");
    again("counters");
    openDesign(d);
  } catch (e) {
    fail(e);
  }
}
export async function duplicateDesign(d: Design) {
  try {
    await ipc.saveDesign({ ...d, id: "", name: `${d.name} copy` });
    again("designs");
    say({ tone: "ok", title: `Copied ${d.name}.` });
  } catch (e) {
    fail(e);
  }
}
export async function deleteDesign(d: Design) {
  try {
    if (useEditor.getState().design?.id === d.id) await closeDesign();
    await ipc.deleteDesign(d.id);
    again("designs");
    say({
      tone: "info",
      title: `Deleted ${d.name}.`,
      action: { label: "Undo", run: () => ipc.restoreDesign(d.id).then(() => again("designs"), fail) },
    });
  } catch (e) {
    fail(e);
  }
}
export async function openFile(path?: string) {
  const p = path ?? (await open({ title: "Open a label", filters: [{ name: "Tagpress label", extensions: ["tagpress"] }] }));
  if (typeof p !== "string") return;
  try {
    const d = await ipc.importDesign(p);
    again("designs");
    again("tables");
    openDesign(d);
  } catch (e) {
    fail(e);
  }
}
export async function openPrint(design?: string, ids?: number[]) {
  await save();
  if (design) setting("design", design);
  useApp.setState({ toPrint: { design, ids } });
  go("print");
}

export function requestFor(d: Design): Request {
  const rows: Rows = d.table ? { type: "all", table: d.table } : { type: "none" };
  return { design: d, rows, copies: { type: "same", n: 1 } as Copies, printer: "", start: 0, skipBad: false };
}
export async function exportLabel(kind: "pdf" | "png" | "zpl" | "tspl" | "file") {
  await save();
  const d = useEditor.getState().design;
  if (!d) return;
  if (kind === "pdf" || kind === "png") return exportJob(kind, requestFor(d));
  try {
    if (kind === "file") {
      const path = await saveAs({
        title: "Save a copy to share",
        defaultPath: `${fileName(d.name)}.tagpress`,
        filters: [{ name: "Tagpress label", extensions: ["tagpress"] }],
      });
      if (!path) return;
      await ipc.exportDesign(d, path);
      say({ tone: "ok", title: "Saved a copy to share.", body: "It holds the label and its pictures, not your records." });
    } else {
      const { ids, at } = useEditor.getState();
      const id = ids[at];
      const rows: Rows = d.table && id !== undefined ? { type: "some", table: d.table, ids: [id] } : { type: "none" };
      openDialog({ kind: "code", talk: kind.toUpperCase(), text: await ipc.code({ ...requestFor(d), rows }, kind) });
    }
  } catch (e) {
    fail(e);
  }
}
/** Save labels as a file. Labels with problems are only left out when asked. */
export async function exportJob(kind: "pdf" | "png", r: Request): Promise<void> {
  const to =
    kind === "pdf"
      ? await saveAs({
          title: "Save labels as PDF",
          defaultPath: `${fileName(r.design.name)}.pdf`,
          filters: [{ name: "PDF", extensions: ["pdf"] }],
        })
      : await open({ title: "Choose a folder for the pictures", directory: true });
  if (typeof to !== "string") return;
  const dpi = Number(useApp.getState().settings.pngDpi ?? 300);
  const done = await runJob(kind === "pdf" ? "Saving the PDF" : "Saving pictures", (id, tick) =>
    bad(
      () => (kind === "pdf" ? ipc.exportPdf(r, to, id, tick) : ipc.exportPng(r, to, dpi, id, tick)),
      () => exportJob(kind, { ...r, skipBad: true }),
    ),
  );
  if (done) finished(done, kind === "pdf" ? `Saved ${plural(done.labels, "label")} as PDF.` : `Saved ${plural(done.labels, "picture")}.`);
}
/** Turns "some labels are bad" into a question with a way on. */
async function bad(f: () => Promise<Printed>, without: () => void, onPaper?: () => void): Promise<Printed | null> {
  try {
    return await f();
  } catch (e) {
    if (isAppError(e) && e.code === "paper" && onPaper) {
      const name = units() === "in" ? "Letter" : "A4";
      say({
        tone: "error",
        title: e.message,
        body: `You can print on ${name} paper and cut the labels out.`,
        action: { label: `Print on ${name}`, run: onPaper },
      });
      return null;
    }
    if (!isAppError(e) || e.code !== "bad_labels") throw e;
    say({
      tone: "error",
      title: e.message,
      body: "Open Print to see why, or leave those labels out.",
      action: { label: "Leave them out", run: without },
    });
    return null;
  }
}
export function finished(done: Printed, title: string) {
  again("history");
  again("counters");
  const out = done.output;
  say({
    tone: "ok",
    title,
    body: done.skipped ? `${plural(done.skipped, "label")} left out.` : undefined,
    action: out ? { label: "Show in folder", run: () => ipc.showInFolder(out).catch(fail) } : undefined,
  });
}
/** Where a printer that writes files should write. Null means the person changed their mind. */
export async function outputFor(p: Printer, name: string): Promise<{ path?: string } | null> {
  const queues = queries.getQueryData<{ queues: Queue[] }>(["printers"])?.queues;
  const via = p.via;
  const toFile = via.type === "file" || (via.type === "queue" && p.talk === "windows" && queues?.find((q) => q.name === via.name)?.toFile);
  if (!toFile) return {};
  const ext = p.talk === "zpl" ? "zpl" : p.talk === "tspl" ? "tspl" : p.name.includes("XPS") ? "oxps" : "pdf";
  const path = await saveAs({
    title: `Save what ${p.name} prints`,
    defaultPath: `${fileName(name)}.${ext}`,
    filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
  });
  return path ? { path } : null;
}
/** `chosen` carries a file name over to a second try, so nobody is asked for it twice. */
export async function printJob(r: Request, p: Printer, chosen?: { path?: string }): Promise<Printed | null> {
  const out = chosen ?? (await outputFor(p, r.design.name));
  if (!out) return null;
  // A printer without this roll can still print it on paper, to cut out.
  const onPaper = () => {
    const kind = units() === "in" ? "letter" : "a4";
    setting("roll", JSON.stringify({ ...readPapers(useApp.getState().settings.roll), [p.id]: kind }));
    printJob({ ...r, plain: PAPERS[kind].size }, p, out);
  };
  const done = await runJob(`Printing ${r.design.name}`, (id, tick) =>
    bad(
      () => ipc.print({ ...r, output: out.path }, id, tick),
      () => printJob({ ...r, skipBad: true }, p, out),
      onPaper,
    ),
  );
  if (done) finished(done, `Sent ${plural(done.labels, "label")} to ${p.name}.`);
  return done;
}
