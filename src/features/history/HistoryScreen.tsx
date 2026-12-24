// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconFolder, IconPrinter, IconTrash } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import clsx from "clsx";
import { useDeferredValue, useEffect, useRef, useState } from "react";
import { again, useDesigns, useHistory, usePrinters } from "@/app/query";
import { fail, go, openDialog, runJob, say, setting, useApp } from "@/app/store";
import { fitted, LabelView } from "@/components/LabelView";
import { Button, Choice, fieldClass, IconButton } from "@/components/ui/controls";
import { ipc, type Job } from "@/lib/ipc";
import { save as saveAs } from "@/lib/pick";
import { openDesign } from "../designer/editor";
import { fileName, finished, outputFor, plural } from "../library/actions";
import { Center } from "../library/LibraryScreen";

const when = (t: number) =>
  new Date(t * 1000).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
const dayOf = (t: number) => {
  const d = new Date(t * 1000);
  const today = new Date();
  const ago = Math.round((new Date(today.toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 86400_000);
  return ago === 0 ? "Today" : ago === 1 ? "Yesterday" : d.toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" });
};

export function HistoryScreen() {
  const { data, isPending } = useHistory();
  const [chosen, setChosen] = useState<number | null>(null);
  const [find, setFind] = useState("");
  const wanted = useDeferredValue(find.trim());
  const box = useRef<HTMLDivElement>(null);
  const jobs = data ?? [];
  const list: (Job | string)[] = [];
  let day = "";
  for (const j of jobs) {
    if (dayOf(j.at) !== day) {
      day = dayOf(j.at);
      list.push(day);
    }
    list.push(j);
  }
  const rows = useVirtualizer({
    count: list.length,
    getScrollElement: () => box.current,
    estimateSize: (i) => (typeof list[i] === "string" ? 38 : 44),
    overscan: 10,
  });
  if (isPending) return <div className="flex-1" />;
  if (!jobs.length)
    return (
      <Center
        title="Nothing printed yet"
        text="Every print and every saved file is kept here, with its records and numbers, so you can print it again exactly as it was."
      >
        <Button tone="main" onClick={() => go("print")}>
          Go to Print
        </Button>
      </Center>
    );
  const job = jobs.find((j) => j.id === chosen) ?? (jobs[0] as Job);
  return (
    <div className="flex min-h-0 flex-1">
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex h-11 shrink-0 items-center gap-3 border-b border-line px-4">
          <h1 className="press text-[20px]/7">History</h1>
          <span className="num text-ink-2">
            {plural(
              jobs.reduce((a, j) => a + j.labels, 0),
              "label",
            )}{" "}
            so far
          </span>
          <span className="flex-1" />
          <input
            data-find
            type="search"
            aria-label="Find printed labels"
            placeholder="Find a batch, date or product"
            spellCheck={false}
            value={find}
            onChange={(e) => setFind(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && setFind("")}
            className={clsx(fieldClass, "w-64!")}
          />
          <IconButton
            icon={IconTrash}
            label="Clear the history"
            onClick={() =>
              openDialog({
                kind: "ask",
                title: "Clear the history?",
                text: "The list of past prints goes, and they can no longer be printed again from here. Your labels and tables stay.",
                yes: "Clear history",
                danger: true,
                run: () => ipc.clearHistory().then(() => again("history"), fail),
              })
            }
          />
        </div>
        {wanted && <Printed find={wanted} job={job.id} onJob={setChosen} />}
        <div ref={box} className={clsx("min-h-0 flex-1 overflow-auto", wanted && "hidden")}>
          <div className="relative" style={{ height: rows.getTotalSize() }}>
            {rows.getVirtualItems().map((v) => {
              const j = list[v.index];
              if (!j) return null;
              const place = { height: v.size, transform: `translateY(${v.start}px)` };
              if (typeof j === "string")
                return (
                  <h2 key={v.key} className="press absolute inset-x-0 flex items-end px-4 pb-1 text-[15px] text-ink-2" style={place}>
                    {j}
                  </h2>
                );
              return (
                <button
                  key={v.key}
                  type="button"
                  aria-current={j.id === job.id}
                  onClick={() => setChosen(j.id)}
                  className={clsx(
                    "absolute inset-x-0 grid grid-cols-[92px_minmax(0,1.4fr)_minmax(0,1fr)_110px] items-center gap-3 border-b border-line px-4 text-left",
                    j.id === job.id ? "bg-tape text-on-tape" : "hover:bg-hover",
                  )}
                  style={place}
                >
                  <span className="num text-sm">
                    {new Date(j.at * 1000).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}
                  </span>
                  <span className="press truncate text-[16px]">{j.name}</span>
                  <span className="truncate">{j.printer}</span>
                  <span
                    className={clsx(
                      "num text-right",
                      j.status !== "done" && "font-medium",
                      j.status === "failed" && j.id !== job.id && "text-stop",
                    )}
                  >
                    {j.status === "failed" ? "Failed" : j.status === "stopped" ? `Stopped, ${j.labels}` : plural(j.labels, "label")}
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      </div>
      <Detail job={job} />
    </div>
  );
}

/** Every label that carried a batch, a date or a word, whenever it was printed. */
function Printed({ find, job, onJob }: { find: string; job: number; onJob: (id: number) => void }) {
  const [slow, setSlow] = useState(find);
  useEffect(() => {
    const t = setTimeout(() => setSlow(find), 250);
    return () => clearTimeout(t);
  }, [find]);
  const { data, isFetching, error } = useQuery({ queryKey: ["history", "find", slow], queryFn: () => ipc.findPrinted(slow), gcTime: 0 });
  const save = async () => {
    const path = await saveAs({
      title: "Save the list",
      defaultPath: `Labels with ${fileName(slow)}.csv`,
      filters: [{ name: "CSV", extensions: ["csv"] }],
    });
    if (!path) return;
    ipc.saveFound(slow, path).then(
      (n) =>
        say({
          tone: "ok",
          title: `Saved ${plural(n, "line")}.`,
          action: { label: "Show in folder", run: () => ipc.showInFolder(path).catch(fail) },
        }),
      fail,
    );
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div role="status" className="flex min-h-11 shrink-0 items-center gap-3 border-b border-line px-4 py-1.5">
        <p className="num min-w-0 flex-1">
          {error ? (
            "The history could not be searched. Try again."
          ) : !data || isFetching ? (
            "Looking through past prints"
          ) : data.hits.length ? (
            <>
              <strong className="font-semibold">
                {plural(data.labels, "label")} in {plural(data.jobs, "print")}
              </strong>{" "}
              carried “{slow}”.
            </>
          ) : (
            `No printed label carried “${slow}”.`
          )}
          {data?.cut && " Older prints were not reached. Type more to narrow it down."}
        </p>
        {!!data?.hits.length && <Button onClick={save}>Save this list</Button>}
      </div>
      <ul className="min-h-0 flex-1 overflow-auto">
        {data?.hits.slice(0, 300).map((h, i) => (
          <li key={i}>
            <button
              type="button"
              aria-current={h.job === job}
              onClick={() => onJob(h.job)}
              className={clsx(
                "grid min-h-12 w-full grid-cols-[112px_minmax(0,1fr)_minmax(0,1.3fr)_84px] items-center gap-3 border-b border-line px-4 py-1.5 text-left",
                h.job === job ? "bg-press" : "hover:bg-hover",
              )}
            >
              <span className="num text-sm">{when(h.at)}</span>
              <span className="min-w-0">
                <span className="press block truncate text-[16px]">{h.name || h.design}</span>
                <span className="block truncate text-sm text-ink-2">{h.design}</span>
              </span>
              <span className="num line-clamp-2 text-sm break-words">{h.text}</span>
              <span className="num text-right">{plural(h.labels, "label")}</span>
            </button>
          </li>
        ))}
        {data && data.hits.length > 300 && (
          <li className="px-4 py-3 text-ink-2">The first 300 are shown. The saved list holds all of them.</li>
        )}
      </ul>
    </div>
  );
}

function Detail({ job }: { job: Job }) {
  const kept = useQuery({ queryKey: ["job", job.id], queryFn: () => ipc.historyJob(job.id) });
  const printers = usePrinters().data?.list ?? [];
  const designs = useDesigns().data ?? [];
  const busy = useApp((s) => !!s.job);
  const used = printers.find((p) => p.id === kept.data?.printer);
  const [other, setOther] = useState<string | null>(null);
  const printer = printers.find((p) => p.id === other) ?? used ?? printers[0];
  const thumb = useQuery({
    queryKey: ["jobThumb", job.id],
    queryFn: async () => (kept.data ? ((await ipc.thumbs([kept.data.design], [kept.data.records[0] ?? {}]))[0] ?? null) : null),
    enabled: !!kept.data,
  });
  const design = kept.data?.design;
  const f = design ? fitted(design.stock.w, design.stock.h, 236, 190, 5) : { width: 200, height: 120, k: 1 };
  const still = designs.find((d) => d.design.id === design?.id);
  const file = job.note.match(/^[A-Z]:\\|^\\\\/) ? job.note : null;
  return (
    <aside aria-label="About this print" className="flex w-[300px] shrink-0 flex-col overflow-y-auto border-l border-line">
      <div className="bench grid min-h-60 place-items-center p-6">
        {thumb.data && design ? (
          <LabelView label={thumb.data} paper={design.paper} width={f.width} title={job.name} />
        ) : (
          <div className="waiting" style={{ width: f.width, height: f.height }} />
        )}
      </div>
      <div className="flex flex-col gap-3 p-4">
        <div>
          <h2 className="press text-[20px]/7 leading-tight">{job.name}</h2>
          <p className="num text-ink-2">
            {when(job.at)}, {plural(job.labels, "label")} from {plural(job.records, "record")}
          </p>
        </div>
        {job.status !== "done" && (
          <p className="font-medium">{job.status === "stopped" ? `You stopped this after ${plural(job.labels, "label")}.` : job.note}</p>
        )}
        {file && (
          <Button icon={IconFolder} onClick={() => ipc.showInFolder(file).catch(fail)}>
            Show in folder
          </Button>
        )}
        <div className="flex flex-col gap-2 border-t border-line pt-3">
          <Choice
            label="Print it again on"
            value={printer?.id ?? null}
            options={printers.map((p) => ({ value: p.id, label: p.name }))}
            onValue={setOther}
          />
          <Button
            tone="main"
            icon={IconPrinter}
            disabled={!printer || busy}
            onClick={async () => {
              if (!printer) return;
              const out = await outputFor(printer, job.name);
              if (!out) return;
              const done = await runJob(`Printing ${job.name} again`, (id, tick) =>
                ipc.reprint(job.id, printer.id, out.path ?? null, id, tick),
              );
              if (done) finished(done, `Sent ${plural(done.labels, "label")} to ${printer.name}.`);
            }}
          >
            Print again
          </Button>
          <p className="text-sm text-ink-2">Same records, dates and numbers as before. Counters do not move.</p>
        </div>
        {still && (
          <Button
            tone="quiet"
            onClick={() => {
              setting("design", still.design.id);
              openDesign(still.design);
            }}
          >
            Open this label
          </Button>
        )}
      </div>
    </aside>
  );
}
