// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconArrowDown, IconArrowUp, IconPlus, IconTrash } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { again, useCounters, useTables } from "@/app/query";
import { closeDialog, fail, go, say, setting } from "@/app/store";
import { Button, Choice, fieldClass, IconButton, NumberField, TextField, Toggle } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { type Counter, ipc, isAppError, type Table } from "@/lib/ipc";
import { draw } from "../designer/editor";
import { plural } from "../library/actions";
import { tableChanged } from "../records/RecordsScreen";

function arrived(t: Table) {
  closeDialog();
  tableChanged();
  setting("table", t.id);
  go("records");
  say({ tone: "ok", title: `Added ${t.name} with ${plural(t.rows, "row")}.` });
}
const reason = (e: unknown) => (isAppError(e) ? `${e.message} ${e.hint}` : "This did not work. Try again.");

function Peek({ columns, rows }: { columns: string[]; rows: string[][] }) {
  return (
    <div className="max-h-64 overflow-auto rounded border border-line bg-field">
      <table className="num w-full text-left">
        <thead className="press sticky top-0 bg-card text-[15px]">
          <tr>
            {columns.map((c, i) => (
              <th key={i} className="border-r border-b border-line px-2 py-1 font-semibold whitespace-nowrap last:border-r-0">
                {c}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.slice(0, 30).map((r, i) => (
            <tr key={i}>
              {columns.map((_, k) => (
                <td key={k} className="max-w-64 truncate border-r border-b border-line px-2 py-1 last:border-r-0">
                  {r[k]}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function ImportDialog({ path }: { path: string }) {
  const file = path.split(/[\\/]/).pop() ?? path;
  const [title, setTitle] = useState(file.replace(/\.[^.]+$/, ""));
  const [sheet, setSheet] = useState<string | null>(null);
  const [headers, setHeaders] = useState(true);
  const [busy, setBusy] = useState(false);
  const look = useQuery({
    queryKey: ["look", path, sheet, headers],
    queryFn: () => ipc.lookAtTable(path, sheet, headers),
    staleTime: 0,
    gcTime: 0,
    placeholderData: (p) => p,
  });
  const s = look.data;
  return (
    <Dialog
      title={`Import ${file}`}
      width={760}
      onClose={closeDialog}
      footer={
        <>
          <span className="num mr-auto text-ink-2">{s && `${plural(s.total, "row")}, ${plural(s.columns.length, "column")}`}</span>
          <Button onClick={closeDialog}>Cancel</Button>
          <Button
            tone="main"
            busy={busy}
            disabled={!s?.total || !!look.error}
            onClick={async () => {
              setBusy(true);
              try {
                arrived(await ipc.importTable(path, sheet, headers, title || "Table"));
              } catch (e) {
                fail(e);
                setBusy(false);
              }
            }}
          >
            Import
          </Button>
        </>
      }
    >
      {look.error ? (
        <p className="text-stop">{reason(look.error)}</p>
      ) : (
        <div className="flex flex-col gap-3">
          <div className="grid grid-cols-2 gap-3">
            <TextField label="Name of the table" value={title} onValue={setTitle} />
            {(s?.sheets.length ?? 0) > 1 && (
              <Choice
                label="Sheet"
                value={sheet ?? s?.sheets[0] ?? ""}
                options={(s?.sheets ?? []).map((v) => ({ value: v, label: v }))}
                onValue={setSheet}
              />
            )}
          </div>
          <Toggle label="The first row holds the column names" value={headers} onValue={setHeaders} />
          {s ? <Peek columns={s.columns} rows={s.rows} /> : <div className="waiting h-40 rounded" />}
          {s?.notes.map((n) => (
            <p key={n}>{n}</p>
          ))}
          <p className="text-sm text-ink-2">
            Codes keep their zeros in front. After changing the file, use “Read again” to bring the changes in.
          </p>
        </div>
      )}
    </Dialog>
  );
}
export function PasteDialog() {
  const [text, setText] = useState("");
  const [title, setTitle] = useState("Pasted list");
  const [headers, setHeaders] = useState(true);
  const look = useQuery({
    queryKey: ["pasted", text, headers],
    queryFn: () => ipc.cellsFromText(text, headers),
    enabled: text.trim().length > 0,
    gcTime: 0,
  });
  const s = text.trim() ? look.data : undefined;
  return (
    <Dialog
      title="Paste cells"
      text="Copy cells in Excel, Google Sheets or a web page, then paste them here."
      width={680}
      onClose={closeDialog}
      footer={
        <>
          <Button onClick={closeDialog}>Cancel</Button>
          <Button
            tone="main"
            disabled={!s?.rows.length}
            onClick={() => s && ipc.newTable(title || "Pasted list", s.columns, s.rows).then(arrived, fail)}
          >
            {s?.rows.length ? `Add ${plural(s.rows.length, "row")}` : "Add"}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <textarea
          data-autofocus
          aria-label="Cells"
          placeholder="Paste here with Ctrl V"
          value={text}
          onChange={(e) => setText(e.target.value)}
          rows={s ? 3 : 8}
          className={`${fieldClass} num h-auto resize-none py-2`}
        />
        {s && (
          <>
            <TextField label="Name of the table" value={title} onValue={setTitle} />
            <Toggle label="The first row holds the column names" value={headers} onValue={setHeaders} />
            <Peek columns={s.columns} rows={s.rows} />
          </>
        )}
        {look.error && <p className="text-stop">{reason(look.error)}</p>}
      </div>
    </Dialog>
  );
}
export function NewTableDialog() {
  const [title, setTitle] = useState("Products");
  const [columns, setColumns] = useState("Name, Price, SKU");
  const [error, setError] = useState("");
  const list = columns
    .split(/[,;\n]/)
    .map((c) => c.trim())
    .filter(Boolean);
  return (
    <Dialog
      title="New table"
      width={440}
      onClose={closeDialog}
      footer={
        <>
          <Button onClick={closeDialog}>Cancel</Button>
          <Button
            tone="main"
            disabled={!list.length}
            onClick={() => ipc.newTable(title || "Products", list, [Array(list.length).fill("")]).then(arrived, (e) => setError(reason(e)))}
          >
            Make the table
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <TextField data-autofocus label="Name" value={title} onValue={setTitle} />
        <TextField
          label="Columns, with commas between"
          value={columns}
          onValue={setColumns}
          error={error}
          hint="You can add, rename and move them later."
        />
      </div>
    </Dialog>
  );
}
export function ColumnsDialog({ table }: { table: string }) {
  const t = useTables().data?.find((x) => x.id === table);
  const [list, setList] = useState(() => (t?.columns ?? []).map((name, from) => ({ name, from: from as number | null })));
  const [error, setError] = useState("");
  const put = (l: typeof list) => {
    setError("");
    setList(l);
  };
  const swap = (i: number, k: number) => {
    const l = [...list];
    const [a, b] = [l[i], l[k]];
    if (a && b) [l[i], l[k]] = [b, a];
    put(l);
  };
  const lost = (t?.columns ?? []).filter((_, i) => !list.some((c) => c.from === i));
  return (
    <Dialog
      title="Columns"
      text="Labels find their data by column name. After renaming one, pick the field again on the labels that use it."
      width={460}
      onClose={closeDialog}
      footer={
        <>
          <Button onClick={closeDialog}>Cancel</Button>
          <Button
            tone="main"
            onClick={() =>
              ipc
                .setColumns(
                  table,
                  list.map((c) => c.name),
                  list.map((c) => c.from),
                )
                .then(
                  () => {
                    closeDialog();
                    tableChanged();
                  },
                  (e) => setError(reason(e)),
                )
            }
          >
            Save columns
          </Button>
        </>
      }
    >
      <ul className="flex flex-col gap-1.5">
        {list.map((c, i) => (
          <li key={i} className="flex items-center gap-1">
            <TextField
              bare
              label={`Column ${i + 1}`}
              value={c.name}
              onValue={(name) => put(list.map((x, k) => (k === i ? { ...x, name } : x)))}
            />
            <IconButton icon={IconArrowUp} label="Move left" disabled={i === 0} onClick={() => swap(i, i - 1)} />
            <IconButton icon={IconArrowDown} label="Move right" disabled={i === list.length - 1} onClick={() => swap(i, i + 1)} />
            <IconButton
              icon={IconTrash}
              label="Remove column"
              disabled={list.length < 2}
              onClick={() => put(list.filter((_, k) => k !== i))}
            />
          </li>
        ))}
      </ul>
      <Button icon={IconPlus} className="mt-2" onClick={() => put([...list, { name: "", from: null }])}>
        Add a column
      </Button>
      {lost.length > 0 && (
        <p className="mt-2 text-stop">
          {lost.join(", ")} and everything in {lost.length === 1 ? "it" : "them"} will be removed. This cannot be undone.
        </p>
      )}
      {error && <p className="mt-2 text-stop">{error}</p>}
    </Dialog>
  );
}
export function CountersDialog() {
  const list = useCounters().data ?? [];
  const [edit, setEdit] = useState<{ old: string | null; c: Counter } | null>(null);
  const [error, setError] = useState("");
  const changed = () => {
    again("counters");
    again("strip");
    again("thumbs");
    draw();
  };
  const show = (c: Counter, k: number) => String(Math.abs(c.next + c.step * k)).padStart(c.width, "0");
  if (edit) {
    const { c } = edit;
    const set = (p: Partial<Counter>) => setEdit({ ...edit, c: { ...c, ...p } });
    return (
      <Dialog
        title={edit.old ? `Counter ${edit.old}` : "New counter"}
        width={440}
        onClose={() => setEdit(null)}
        footer={
          <>
            <Button onClick={() => setEdit(null)}>Back</Button>
            <Button
              tone="main"
              onClick={() =>
                ipc.saveCounter(edit.old, c).then(
                  () => {
                    changed();
                    setEdit(null);
                  },
                  (e) => setError(reason(e)),
                )
              }
            >
              Save counter
            </Button>
          </>
        }
      >
        <div className="grid grid-cols-2 gap-3">
          <div className="col-span-2">
            <TextField data-autofocus label="Name" value={c.name} onValue={(name) => set({ name })} error={error} />
          </div>
          <NumberField
            label="Next number"
            value={c.next}
            min={0}
            max={9_999_999_999}
            places={0}
            onValue={(n) => set({ next: Math.round(n) })}
          />
          <NumberField label="Goes up by" value={c.step} min={-1000} max={1000} places={0} onValue={(n) => set({ step: Math.round(n) })} />
          <NumberField
            label="Digits, with zeros in front"
            value={c.width}
            min={1}
            max={20}
            places={0}
            onValue={(n) => set({ width: Math.round(n) })}
          />
          <Choice
            label="Moves on"
            value={c.perLabel ? "label" : "record"}
            options={[
              { value: "label", label: "With every label" },
              { value: "record", label: "With every record" },
            ]}
            onValue={(v) => set({ perLabel: v === "label" })}
          />
          <p className="num col-span-2 rounded border border-line bg-field p-2">
            {show(c, 0)}, {show(c, 1)}, {show(c, 2)} <span className="text-ink-2">and so on</span>
          </p>
        </div>
      </Dialog>
    );
  }
  const fresh = () => {
    setError("");
    setEdit({ old: null, c: { name: "Batch", next: 1, step: 1, width: 4, perLabel: true } });
  };
  return (
    <Dialog
      title="Counters"
      text="A counter remembers its last number. It moves on when labels are really printed or saved."
      width={500}
      onClose={closeDialog}
      footer={
        <>
          <Button icon={IconPlus} onClick={fresh}>
            New counter
          </Button>
          <Button tone="main" onClick={closeDialog}>
            Done
          </Button>
        </>
      }
    >
      {list.length ? (
        <ul>
          {list.map((c) => (
            <li key={c.name} className="flex h-10 items-center gap-2 border-b border-line">
              <span className="flex-1 truncate font-medium">{c.name}</span>
              <span className="num text-ink-2">next is {show(c, 0)}</span>
              <Button
                tone="quiet"
                onClick={() => {
                  setError("");
                  setEdit({ old: c.name, c });
                }}
              >
                Change
              </Button>
              <IconButton
                icon={IconTrash}
                label={`Delete ${c.name}`}
                onClick={() =>
                  ipc.deleteCounter(c.name).then(() => {
                    changed();
                    say({
                      tone: "info",
                      title: `Deleted the counter ${c.name}.`,
                      action: { label: "Undo", run: () => ipc.saveCounter(null, c).then(changed, fail) },
                    });
                  }, fail)
                }
              />
            </li>
          ))}
        </ul>
      ) : (
        <p className="py-2 text-ink-2">No counters yet. Make one for batch numbers, asset tags or box numbers.</p>
      )}
    </Dialog>
  );
}
