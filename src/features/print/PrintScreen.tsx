// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import {
  IconAdjustments,
  IconAlertTriangle,
  IconChevronLeft,
  IconChevronRight,
  IconCircleCheck,
  IconDownload,
  IconPlus,
  IconPrinter,
} from "@tabler/icons-react";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import clsx from "clsx";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useCounters, useDesigns, usePrinters, useTables } from "@/app/query";
import { go, openDialog, setting, units, useApp, useUnits } from "@/app/store";
import { fitted, LabelView } from "@/components/LabelView";
import { Roll } from "@/components/Roll";
import { Button, Choice, IconButton, Segments, Stepper } from "@/components/ui/controls";
import { Menu } from "@/components/ui/overlays";
import {
  type AppError,
  type Copies,
  type Design,
  ipc,
  isAppError,
  type Printer,
  type Progress,
  type Report,
  type Request,
  type Rows,
} from "@/lib/ipc";
import { jobNumber } from "@/lib/job";
import { size } from "@/lib/units";
import { save, useEditor } from "../designer/editor";
import { Issues, Section } from "../designer/Inspector";
import { exportJob, newLabel, plural, printJob } from "../library/actions";
import { Center } from "../library/LibraryScreen";
import { PAPERS, readPapers } from "./paper";

export const newPrinter = (): Printer => ({
  id: "",
  name: "Label printer",
  talk: "zpl",
  via: { type: "network", host: "", port: 9100 },
  dpi: 203,
  mono: true,
  dx: 0,
  dy: 0,
  sx: 100,
  sy: 100,
  thermal: { native: true, darkness: null, speed: null, after: "tear", flip: false },
});

function useCheck(r: Request | null) {
  const [report, setReport] = useState<Report | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [busy, setBusy] = useState(false);
  const key = JSON.stringify(r);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key says it all
  useEffect(() => {
    if (!r) return;
    const id = jobNumber();
    let live = true;
    setBusy(true);
    const t = setTimeout(() => {
      ipc
        .check(r, id, (p) => live && setProgress(p))
        .then((x) => {
          if (!live) return;
          setReport(x);
          setError(null);
        })
        .catch((e) => {
          if (!live) return;
          setReport(null);
          setError(isAppError(e) ? e : { code: "internal", message: "This job could not be checked.", hint: "Try again." });
        })
        .finally(() => {
          if (!live) return;
          setBusy(false);
          setProgress(null);
        });
    }, 350);
    return () => {
      live = false;
      clearTimeout(t);
      ipc.stop(id).catch(() => {});
    };
  }, [key]);
  return { report, error, busy, progress };
}

export function PrintScreen() {
  const designs = useDesigns();
  const settings = useApp((s) => s.settings);
  const editing = useEditor((s) => s.design);
  const list = designs.data ?? [];
  const wanted = useApp((s) => s.toPrint?.design) ?? settings.design;
  const found = list.find((d) => d.design.id === wanted)?.design ?? list[0]?.design;
  const design = found && editing?.id === found.id ? editing : found;
  useEffect(() => void save(), []);
  if (designs.isPending) return <div className="flex-1" />;
  if (!design)
    return (
      <Center title="Nothing to print yet" text="Make a label first, or start from one of the ready-made ones.">
        <Button tone="main" onClick={() => go("labels")}>
          See ready-made labels
        </Button>
        <Button onClick={newLabel}>Start from a blank label</Button>
      </Center>
    );
  return <Job key={design.id} design={design} all={list.map((d) => d.design)} />;
}

function Job({ design, all }: { design: Design; all: Design[] }) {
  const u = useUnits();
  const settings = useApp((s) => s.settings);
  const picked = useApp((s) => s.toPrint?.ids);
  const job = useApp((s) => s.job);
  const tables = useTables().data;
  const counters = useCounters().data ?? [];
  const printers = usePrinters();
  const table = tables?.find((t) => t.id === design.table);
  const [scope, setScope] = useState<"all" | "some">(picked?.length ? "some" : "all");
  const [copies, setCopies] = useState<Copies>({ type: "same", n: 1 });
  const [start, setStart] = useState(0);
  const list = printers.data?.list ?? [];
  const printer = list.find((p) => p.id === settings.printer) ?? list[0];
  const queue = printers.data?.queues.find((q) => printer?.via.type === "queue" && q.name === printer.via.name);

  const rows: Rows = useMemo(
    () =>
      !design.table
        ? { type: "none" }
        : scope === "some" && picked?.length
          ? { type: "some", table: design.table, ids: picked }
          : { type: "all", table: design.table },
    [design.table, scope, picked],
  );
  const onRoll = design.stock.media.type === "roll";
  const papers = readPapers(settings.roll);
  const own = printer?.talk === "windows" && onRoll ? papers[printer.id] : undefined;
  // A printer without this roll gets ordinary paper, unless told otherwise.
  const [lacks, setLacks] = useState<string | null>(null);
  const usual = units() === "in" ? "letter" : "a4";
  const paper = printer?.talk === "windows" && onRoll ? (own ?? (lacks === printer.id ? usual : "roll")) : "roll";
  const plain = paper === "roll" ? null : PAPERS[paper].size;
  const request: Request = { design, rows, copies, printer: printer?.id ?? "", start, plain, skipBad: false };
  const { report, error, busy, progress } = useCheck(printers.isPending ? null : request);
  useEffect(() => {
    if (error?.code === "paper" && !own && printer) setLacks(printer.id);
  }, [error, own, printer]);
  const good = report ? report.labels - report.badLabels : 0;
  const used = counters.filter((c) => JSON.stringify(design.objects).includes(`#counter:${c.name}`));
  const sheet = design.stock.media.type === "sheet" || !!plain;
  const numeric = table?.columns ?? [];
  const problems = report?.groups ?? [];

  return (
    <div className="flex min-h-0 flex-1">
      <aside aria-label="What to print" className="flex w-[288px] shrink-0 flex-col overflow-y-auto border-r border-line">
        <Section title="Label">
          <Choice
            bare
            label="Label to print"
            value={design.id}
            options={all.map((d) => ({ value: d.id, label: d.name, note: size(d.stock.w, d.stock.h, u) }))}
            onValue={(id) => {
              setting("design", id);
              useApp.setState({ toPrint: { design: id } });
            }}
          />
        </Section>
        <Section title="Records">
          {design.table ? (
            <>
              {picked?.length ? (
                <Segments
                  label="Which records"
                  value={scope}
                  options={[
                    { value: "some", label: `${picked.length} picked` },
                    { value: "all", label: `All ${table?.rows ?? ""}` },
                  ]}
                  onValue={setScope}
                />
              ) : (
                <p>
                  All {plural(table?.rows ?? 0, "row")} of{" "}
                  <strong className="font-semibold">{table?.name ?? "a table that was deleted"}</strong>.
                </p>
              )}
              <button
                type="button"
                onClick={() => {
                  setting("table", design.table ?? "");
                  go("records");
                }}
                className="self-start text-sm underline underline-offset-2"
              >
                {picked?.length ? "Pick other rows" : "Pick only some rows"}
              </button>
            </>
          ) : (
            <p className="text-ink-2">This label is the same every time.</p>
          )}
        </Section>
        <Section title={design.table ? "How many of each" : "How many"}>
          {table && (
            <Segments
              label="Where the number comes from"
              value={copies.type === "column" ? "column" : "same"}
              options={[
                { value: "same", label: "The same" },
                { value: "column", label: "From a column" },
              ]}
              onValue={(v) =>
                setCopies(
                  v === "same"
                    ? { type: "same", n: 1 }
                    : {
                        type: "column",
                        name: numeric.find((c) => /qty|quantity|stock|count|copies|menge|anzahl/i.test(c)) ?? numeric.at(-1) ?? "",
                      },
                )
              }
            />
          )}
          {copies.type === "column" ? (
            <Choice
              bare
              label="Column with quantities"
              value={copies.name}
              options={numeric.map((c) => ({ value: c, label: c }))}
              onValue={(name) => setCopies({ type: "column", name })}
            />
          ) : (
            <Stepper
              label="Copies"
              value={copies.type === "same" ? copies.n : 1}
              onValue={(n) => setCopies({ type: "same", n })}
              max={10000}
            />
          )}
          {used.map((c) => (
            <p key={c.name} className="num text-sm text-ink-2">
              {c.name} goes on from {String(Math.abs(c.next)).padStart(c.width, "0")}.{" "}
              <button type="button" className="underline underline-offset-2" onClick={() => openDialog({ kind: "counters" })}>
                Change
              </button>
            </p>
          ))}
        </Section>
        <Section
          title="Printer"
          action={
            <IconButton
              icon={IconPlus}
              label="Add a label printer"
              size={26}
              glyph={16}
              onClick={() => openDialog({ kind: "printer", printer: newPrinter() })}
            />
          }
        >
          {printers.error ? (
            <p className="text-stop">Windows could not list your printers. Check that the Print Spooler service is running.</p>
          ) : list.length ? (
            <div className="flex items-end gap-1.5">
              <Choice
                bare
                label="Printer"
                className="flex-1"
                value={printer?.id ?? null}
                options={list.map((p) => ({ value: p.id, label: p.name, note: p.talk === "windows" ? undefined : p.talk.toUpperCase() }))}
                onValue={(id) => setting("printer", id)}
              />
              {printer && (
                <IconButton
                  icon={IconAdjustments}
                  label="Printer settings and lining up"
                  onClick={() => openDialog({ kind: "printer", printer })}
                />
              )}
            </div>
          ) : (
            <p className="text-ink-2">Windows has no printers. Add a label printer by its network address, or save a PDF.</p>
          )}
          {printer?.talk === "windows" && onRoll && (
            <>
              <Segments
                label="What is in the printer"
                value={paper}
                options={[
                  { value: "roll", label: "Label roll" },
                  { value: "a4", label: "A4" },
                  { value: "letter", label: "Letter" },
                ]}
                onValue={(v) => {
                  setStart(0);
                  setting("roll", JSON.stringify({ ...papers, [printer.id]: v }));
                }}
              />
              {plain && (
                <p className="text-sm text-ink-2">
                  {lacks === printer.id && !own ? "This printer has no roll of that size, so the" : "The"} labels are set out on a sheet,
                  with lines to cut along.
                </p>
              )}
            </>
          )}
          {queue?.trouble && (
            <p className="flex gap-1.5">
              <IconAlertTriangle size={17} className="mt-0.5 shrink-0" />
              <span>
                {queue.name} is {queue.trouble === "needs attention" ? "asking for attention" : queue.trouble}. Jobs wait until it is ready.
              </span>
            </p>
          )}
          {printer && (printer.dx !== 0 || printer.dy !== 0 || printer.sx !== 100 || printer.sy !== 100) && (
            <p className="text-sm text-ink-2">Your lining-up correction is used.</p>
          )}
        </Section>
      </aside>
      <Preview
        design={design}
        request={request}
        start={start}
        onStart={sheet ? setStart : undefined}
        sent={job?.title.startsWith("Printing") ? (job.progress?.done ?? 0) : null}
      />
      <aside aria-label="Checks and printing" className="flex w-[284px] shrink-0 flex-col border-l border-line">
        <div className="min-h-0 flex-1 overflow-y-auto">
          <Section title="Checked for this printer">
            {error ? (
              <Issues list={[{ level: "stop", object: null, code: error.code, message: error.message, hint: error.hint }]} />
            ) : !report ? (
              <p className="text-ink-2">Reading every barcode back…</p>
            ) : (
              <div className={clsx("flex flex-col gap-3 transition-opacity duration-120", busy && "opacity-60")}>
                {!problems.length && (
                  <p className="flex gap-2">
                    <IconCircleCheck size={19} className="mt-px shrink-0 text-good" />
                    <span>
                      <strong className="block font-semibold">Ready to print</strong>
                      <span className="num text-ink-2">
                        {report.scanned
                          ? `${plural(report.scanned, "barcode")} read back correctly on ${plural(report.checked, "different label")}${report.sampled ? ", a sample of this long job" : ""}.`
                          : `${plural(report.checked, "different label")} looked at.`}
                      </span>
                    </span>
                  </p>
                )}
                {problems.map((g, i) => (
                  <div key={i}>
                    <Issues list={[g]} />
                    <p className="num mt-0.5 pl-[25px] text-sm text-ink-2">
                      On {plural(g.count, "label")}
                      {design.table && `, row ${g.rows.join(", ")}${g.count > g.rows.length ? "…" : ""}`}
                    </p>
                  </div>
                ))}
              </div>
            )}
          </Section>
        </div>
        <div className="border-t border-line p-3">
          <p className="press num text-xl" data-total>
            {report ? plural(good, "label") : "–"}
          </p>
          <p className="num mb-3 text-sm text-ink-2">
            {progress && busy
              ? `Checking ${progress.done} of ${progress.total}`
              : report
                ? sheet
                  ? `on ${plural(report.pages, "sheet")}`
                  : `${plural(report.pages, "row")} on the roll`
                : error
                  ? "Fix this first"
                  : "Counting"}
            {report && report.badLabels > 0 && `, ${report.badLabels} left out`}
          </p>
          <div className="flex gap-2">
            <Button
              tone="main"
              big
              icon={IconPrinter}
              className="flex-1"
              disabled={!printer || !report || good < 1 || busy || !!job}
              onClick={() => printer && printJob({ ...request, skipBad: (report?.badLabels ?? 0) > 0 }, printer)}
            >
              {report?.badLabels ? `Print the ${good} good ones` : "Print"}
            </Button>
            <Menu
              align="end"
              side="top"
              items={[
                { label: "Save as PDF", run: () => exportJob("pdf", request) },
                { label: "Save as PNG pictures", run: () => exportJob("png", { ...request, plain: null }) },
              ]}
            >
              <button
                type="button"
                aria-label="Save as a file instead"
                title="Save as a file instead"
                className="grid h-10 w-10 place-items-center rounded border border-line-2 bg-field hover:bg-hover active:bg-press"
              >
                <IconDownload size={19} stroke={1.75} />
              </button>
            </Menu>
          </div>
        </div>
      </aside>
    </div>
  );
}

function Preview({
  design,
  request,
  start,
  onStart,
  sent,
}: {
  design: Design;
  request: Request;
  start: number;
  onStart?: (n: number) => void;
  sent: number | null;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState({ w: 500, h: 500 });
  const [page, setPage] = useState(0);
  const u = useUnits();
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const o = new ResizeObserver(() => setRoom({ w: el.clientWidth, h: el.clientHeight }));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  const [count0, setCount0] = useState({
    from: 0,
    count: design.stock.media.type === "sheet" ? design.stock.media.cols * design.stock.media.rows : 14,
  });
  const part = useQuery({
    queryKey: ["stretch", JSON.stringify({ ...request, printer: "" }), count0.from, count0.count],
    queryFn: () => ipc.stretch({ ...request, printer: "" }, count0.from, count0.count),
    placeholderData: keepPreviousData,
    staleTime: 0,
    gcTime: 5000,
  });
  const stock = part.data?.stock ?? design.stock;
  const m = stock.media;
  const per = m.type === "sheet" ? m.cols * m.rows : m.across;
  const roll = m.type === "roll";
  const [from, count] = roll ? [Math.max(0, page - 1), 14] : page === 0 ? [0, per - start] : [page * per - start, per];
  useEffect(() => setCount0({ from, count }), [from, count]);
  const pages = part.data?.pages ?? 1;
  const total = part.data?.labels ?? 0;
  const last = roll ? Math.max(0, total - 1) : pages - 1;
  // biome-ignore lint/correctness/useExhaustiveDependencies: fewer pages may be left than before
  useEffect(() => {
    if (part.data && page > last) setPage(last);
  }, [last]);
  // While printing, the roll runs along with what was sent.
  useEffect(() => {
    if (sent !== null && roll) setPage(Math.min(sent, last));
  }, [sent, roll, last]);
  const step = (n: number) => setPage((p) => Math.max(0, Math.min(last, p + n)));

  let body = null;
  if (!part.data && request.plain) {
    // Until the layout is worked out: the paper it goes on, not a roll.
    const f = fitted(request.plain[0], request.plain[1], room.w - 56, room.h - 88, 4.2);
    body = <div className="label-shadow bg-white" style={{ width: f.width, height: f.height }} />;
  } else if (m.type === "sheet") {
    const f = fitted(m.pageW, m.pageH, room.w - 56, room.h - 88, 4.2);
    const items = new Map((part.data?.items ?? []).filter((i) => i.page === page).map((i) => [i.slot, i]));
    body = (
      <div className="label-shadow relative bg-white" style={{ width: f.width, height: f.height }} data-sheet>
        {Array.from({ length: per }, (_, i) => {
          const [c, r] = [i % m.cols, Math.floor(i / m.cols)];
          const it = items.get(i);
          const skipped = page === 0 && i < start;
          const place = {
            left: (m.left + c * m.pitchX) * f.k,
            top: (m.top + r * m.pitchY) * f.k,
            width: design.stock.w * f.k,
            height: design.stock.h * f.k,
          };
          return (
            <button
              key={i}
              type="button"
              disabled={page > 0 || !onStart}
              aria-label={skipped ? `Place ${i + 1}, already used. Start here` : `Place ${i + 1}. Start here`}
              title={page === 0 ? "Start here" : undefined}
              onClick={() => onStart?.(i)}
              className="group absolute block"
              style={place}
            >
              {it ? (
                <LabelView
                  flat
                  label={it.label}
                  paper={design.paper}
                  width={place.width}
                  height={place.height}
                  title={`Row ${it.row + 1}`}
                />
              ) : (
                <span
                  className={clsx(
                    "block size-full border",
                    skipped
                      ? "border-[#ab9672] bg-[repeating-linear-gradient(135deg,#e6d9c1_0_4px,#f6efe2_4px_9px)]"
                      : "border-dashed border-[#cdbb98]",
                  )}
                />
              )}
              {it && (
                <span
                  className="pointer-events-none absolute inset-0 border border-[#d9ccb4]"
                  style={{ borderRadius: design.stock.shape.kind === "oval" ? "50%" : design.stock.shape.r * f.k }}
                />
              )}
              {page === 0 && <span className="absolute inset-0 outline-[#17130e] group-hover:outline-2 group-focus-visible:outline-2" />}
              {page === 0 && i === start && (
                <span className="press absolute -top-[17px] -left-px z-10 rounded-sm bg-[#ffcf00] px-1 text-xs text-[#17130e] ring-1 ring-[#17130e]">
                  Start
                </span>
              )}
            </button>
          );
        })}
      </div>
    );
  } else {
    const byIndex = new Map((part.data?.items ?? []).map((it, k) => [count0.from + k, it]));
    const f = fitted(design.stock.w, design.stock.h, Math.min(420, room.w * 0.46), Math.min(330, room.h * 0.55), 7);
    const h = f.height + 28;
    body = (
      <div className="relative overflow-hidden" style={{ width: room.w, height: h * 1.2 }}>
        <Roll
          at={page}
          total={Math.max(1, total)}
          pitch={f.width + 18}
          width={room.w}
          height={h}
          steady={sent !== null}
          onPick={sent === null ? setPage : undefined}
          label={(i) => {
            const it = byIndex.get(i);
            return it ? (
              <LabelView flat label={it.label} paper={design.paper} width={f.width} title={`Label ${i + 1}, row ${it.row + 1}`} />
            ) : (
              <div className="waiting" style={{ width: f.width, height: f.height }} />
            );
          }}
        />
      </div>
    );
  }
  return (
    <div className="bench flex min-w-0 flex-1 flex-col">
      <div ref={box} className="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden">
        {part.error ? null : body}
      </div>
      <div className="relative flex h-11 shrink-0 items-center gap-1 border-t border-line bg-card px-3">
        <IconButton
          icon={IconChevronLeft}
          label={roll ? "Previous label" : "Previous sheet"}
          side="top"
          disabled={page === 0}
          onClick={() => step(-1)}
        />
        <span className="press num min-w-28 text-center text-[16px]">
          {!part.data ? "Setting it out" : roll ? `Label ${total ? page + 1 : 0} of ${total}` : `Sheet ${page + 1} of ${pages}`}
        </span>
        <IconButton
          icon={IconChevronRight}
          label={roll ? "Next label" : "Next sheet"}
          side="top"
          disabled={page >= last}
          onClick={() => step(1)}
        />
        <span className="flex-1" />
        <span className="truncate text-sm text-ink-2">
          {!part.data
            ? ""
            : roll
              ? `${size(design.stock.w, design.stock.h, u)} on a roll`
              : start
                ? `Starts at place ${start + 1}. Click another place to change it.`
                : "Sheet partly used? Click the first free place."}
        </span>
      </div>
    </div>
  );
}
