// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconCheck, IconPlus, IconSearch, IconTrash } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import clsx from "clsx";
import { useMemo, useState } from "react";
import { again, useStocks } from "@/app/query";
import { closeDialog, type DialogState, fail, setting, useUnits } from "@/app/store";
import { fitted } from "@/components/LabelView";
import { Button, Choice, fieldClass, LengthField, NumberField, Segments, TextField } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { ipc, isAppError, type OutlineKind, type Stock } from "@/lib/ipc";
import { size } from "@/lib/units";

const SHAPES: { value: OutlineKind; label: string }[] = [
  { value: "rect", label: "Rectangle" },
  { value: "oval", label: "Round or oval" },
  { value: "tag", label: "Tag with cut corners" },
  { value: "arch", label: "Arch" },
  { value: "hexagon", label: "Hexagon" },
  { value: "scallop", label: "Scalloped" },
];
export const ownStock = (): Stock => ({
  id: "",
  vendor: "My sizes",
  code: "",
  name: "My label",
  w: 80,
  h: 50,
  shape: { kind: "rect", r: 2, hole: 0 },
  media: { type: "roll", gap: 3, across: 1, acrossGap: 3, mark: "gap" },
});

export function SizeDialog({ d }: { d: Extract<DialogState, { kind: "size" }> }) {
  const u = useUnits();
  const shelves = useStocks().data ?? [];
  const [name, setName] = useState(d.name ?? "");
  const [find, setFind] = useState("");
  const [vendor, setVendor] = useState<string | null>(null);
  const [stock, setStock] = useState<Stock | null>(d.stock);
  const [own, setOwn] = useState<Stock | null>(null);
  const words = find.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const shown = useMemo(
    () =>
      shelves
        .filter((s) => s.items.length && (!vendor || words.length > 0 || s.vendor === vendor))
        .map((s) => ({
          ...s,
          items: s.items.filter((i) => {
            const text = `${i.vendor} ${i.code} ${i.name} ${size(i.w, i.h, "mm")} ${size(i.w, i.h, "in")}`
              .toLowerCase()
              .replaceAll("×", "x");
            return words.every((w) => text.includes(w) || text.replaceAll(" ", "").includes(w));
          }),
        }))
        .filter((s) => s.items.length),
    [shelves, vendor, words],
  );
  const done = (s: Stock) => {
    closeDialog();
    d.done(s, name.trim());
  };
  if (own)
    return (
      <OwnSize
        start={own}
        back={() => setOwn(null)}
        done={(s) => {
          again("stocks");
          setOwn(null);
          setVendor("My sizes");
          setStock(s);
        }}
      />
    );
  return (
    <Dialog
      flush
      title={d.name === undefined ? "Label size" : "New label"}
      width={860}
      height={600}
      onClose={closeDialog}
      footer={
        <>
          <Segments
            label="Units"
            value={u}
            options={[
              { value: "mm", label: "mm" },
              { value: "in", label: "inches" },
            ]}
            onValue={(v) => setting("units", v)}
          />
          <span className="flex-1" />
          <Button onClick={closeDialog}>Cancel</Button>
          <Button tone="main" disabled={!stock} onClick={() => stock && done(stock)}>
            {d.name === undefined ? "Use this size" : "Make the label"}
          </Button>
        </>
      }
    >
      <nav aria-label="Makers" className="flex w-44 shrink-0 flex-col gap-0.5 border-r border-line p-2">
        {[null, ...shelves.map((s) => s.vendor)].map((v) => (
          <button
            key={v ?? "all"}
            type="button"
            aria-current={v === vendor}
            onClick={() => setVendor(v)}
            className={clsx(
              "flex h-[30px] items-center rounded px-2.5 text-left",
              v === vendor ? "bg-tape text-on-tape" : "hover:bg-hover",
            )}
          >
            {v ?? "All sizes"}
          </button>
        ))}
        <span className="flex-1" />
        <Button
          icon={IconPlus}
          onClick={() =>
            setOwn(
              stock
                ? { ...stock, id: stock.vendor === "My sizes" ? stock.id : "", name: stock.vendor === "My sizes" ? stock.name : "My label" }
                : ownStock(),
            )
          }
        >
          Own size
        </Button>
      </nav>
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex gap-2 border-b border-line p-3">
          {d.name !== undefined && (
            <TextField bare label="Name of the label" placeholder="Name of the label" value={name} onValue={setName} data-autofocus />
          )}
          <div className="relative w-full">
            <IconSearch size={16} className="pointer-events-none absolute top-[7px] left-2 text-ink-2" />
            <input
              aria-label="Find a size"
              placeholder="Find: 5160, L7160, 4x6, 99012"
              value={find}
              onChange={(e) => setFind(e.target.value)}
              className={clsx(fieldClass, "pl-8")}
            />
          </div>
        </div>
        <div className="min-h-0 flex-1 overflow-auto p-3">
          {!shown.length && (
            <p className="p-3 text-ink-2">
              {vendor === "My sizes" && !words.length ? "Sizes you make yourself are kept here." : "No such size on the shelves."}{" "}
              <button type="button" className="font-medium text-ink underline underline-offset-2" onClick={() => setOwn(ownStock())}>
                Make your own
              </button>
            </p>
          )}
          {shown.map((s) => (
            <section key={s.vendor} className="mb-4">
              <h3 className="press mb-1.5 text-[15px] text-ink-2">{s.vendor}</h3>
              <ul className="grid grid-cols-2 gap-1.5">
                {s.items.map((i) => (
                  <li key={i.id} className="relative">
                    <button
                      type="button"
                      aria-pressed={i.id === stock?.id}
                      onClick={() => setStock(i)}
                      onDoubleClick={() => done(i)}
                      className={clsx(
                        "flex h-[62px] w-full items-center gap-3 rounded border px-3 text-left",
                        i.id === stock?.id
                          ? "border-on-tape bg-tape text-on-tape"
                          : "border-line bg-field hover:border-line-2 hover:bg-hover",
                      )}
                    >
                      <Swatch stock={i} />
                      <span className="min-w-0 flex-1">
                        <span className="press num block truncate text-[16px] leading-tight">{i.code || i.name}</span>
                        <span className={clsx("num block truncate text-sm", i.id !== stock?.id && "text-ink-2")}>
                          {size(i.w, i.h, u)}
                          {i.code ? ` · ${i.name}` : ""}
                        </span>
                      </span>
                      {i.id === stock?.id && <IconCheck size={18} />}
                    </button>
                    {s.vendor === "My sizes" && (
                      <button
                        type="button"
                        aria-label={`Delete ${i.name}`}
                        onClick={() => ipc.deleteStock(i.id).then(() => again("stocks"), fail)}
                        className="absolute top-1.5 right-1.5 grid size-6 place-items-center rounded hover:bg-black/10"
                      >
                        <IconTrash size={14} />
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      </div>
    </Dialog>
  );
}

/** How the label looks, drawn from its numbers, small. */
function Swatch({ stock }: { stock: Stock }) {
  const f = fitted(stock.w, stock.h, 44, 44, 0.8);
  const r =
    stock.shape.kind === "oval"
      ? "50%"
      : stock.shape.kind === "arch"
        ? `${f.width / 2}px ${f.width / 2}px 2px 2px`
        : Math.max(1, stock.shape.r * f.k);
  return (
    <span className="grid size-11 shrink-0 place-items-center">
      <span
        className="border border-[#ab9672] bg-white"
        style={{ width: Math.max(6, f.width), height: Math.max(4, f.height), borderRadius: r }}
      />
    </span>
  );
}

function OwnSize({ start, back, done }: { start: Stock; back: () => void; done: (s: Stock) => void }) {
  const u = useUnits();
  const [s, setS] = useState(start);
  const [error, setError] = useState("");
  const set = (p: Partial<Stock>) => {
    setError("");
    setS({ ...s, ...p });
  };
  const m = s.media;
  const media = (p: object) => set({ media: { ...m, ...p } as Stock["media"] });
  const shape = (p: Partial<Stock["shape"]>) => set({ shape: { ...s.shape, ...p } });
  const drawn = useQuery({
    queryKey: ["outline", JSON.stringify([s.w, s.h, s.shape])],
    queryFn: () => ipc.outline(s),
    placeholderData: (p) => p,
    retry: false,
  });
  const view = m.type === "sheet" ? { w: m.pageW, h: m.pageH } : { w: s.w * m.across + m.acrossGap * (m.across - 1), h: s.h };
  const f = fitted(view.w, view.h, 300, 380, 6);
  const spots =
    m.type === "sheet"
      ? Array.from(
          { length: m.cols * m.rows },
          (_, i) => [m.left + (i % m.cols) * m.pitchX, m.top + Math.floor(i / m.cols) * m.pitchY] as const,
        )
      : Array.from({ length: m.across }, (_, i) => [i * (s.w + m.acrossGap), 0] as const);
  return (
    <Dialog
      flush
      title="Own label size"
      width={860}
      height={600}
      onClose={back}
      footer={
        <>
          {error && <p className="mr-auto max-w-[60ch] text-stop">{error}</p>}
          <Button onClick={back}>Back</Button>
          <Button
            tone="main"
            onClick={() =>
              ipc.saveStock({ ...s, code: "" }).then(done, (e) => (isAppError(e) ? setError(`${e.message} ${e.hint}`) : fail(e)))
            }
          >
            Save this size
          </Button>
        </>
      }
    >
      <div className="flex w-[400px] shrink-0 flex-col gap-4 overflow-auto border-r border-line p-4">
        <TextField label="Name" value={s.name} onValue={(name) => set({ name })} data-autofocus />
        <div className="grid grid-cols-2 gap-3">
          <LengthField label="Width" value={s.w} min={5} max={500} onValue={(w) => set({ w })} />
          <LengthField label="Height" value={s.h} min={5} max={500} onValue={(h) => set({ h })} />
          <Choice label="Shape" value={s.shape.kind} options={SHAPES} onValue={(kind) => shape({ kind })} />
          <LengthField
            label="Rounded corners"
            value={s.shape.r}
            min={0}
            max={100}
            disabled={s.shape.kind !== "rect" && s.shape.kind !== "tag"}
            onValue={(r) => shape({ r })}
          />
          <LengthField label="Hole at the top (0 is none)" value={s.shape.hole} min={0} max={20} onValue={(hole) => shape({ hole })} />
        </div>
        <Segments
          label="Comes on"
          value={m.type}
          options={[
            { value: "roll", label: "A roll" },
            { value: "sheet", label: "Sheets" },
          ]}
          onValue={(t) =>
            set({
              media:
                t === "roll"
                  ? { type: "roll", gap: 3, across: 1, acrossGap: 3, mark: "gap" }
                  : {
                      type: "sheet",
                      pageW: u === "in" ? 215.9 : 210,
                      pageH: u === "in" ? 279.4 : 297,
                      left: 10,
                      top: 12,
                      pitchX: s.w + 2,
                      pitchY: s.h,
                      cols: Math.max(1, Math.floor(190 / (s.w + 2))),
                      rows: Math.max(1, Math.floor(270 / s.h)),
                    },
            })
          }
        />
        {m.type === "roll" ? (
          <div className="grid grid-cols-2 gap-3">
            <Choice
              label="Printer finds the next label by"
              value={m.mark}
              options={[
                { value: "gap", label: "The gap between" },
                { value: "black", label: "A black mark" },
                { value: "continuous", label: "Nothing, endless roll" },
              ]}
              onValue={(mark) => media({ mark })}
            />
            <LengthField
              label={m.mark === "black" ? "Height of the mark" : "Gap between labels"}
              value={m.gap}
              min={0}
              max={50}
              onValue={(gap) => media({ gap })}
            />
            <NumberField
              label="Labels side by side"
              value={m.across}
              min={1}
              max={10}
              places={0}
              onValue={(a) => media({ across: Math.round(a) })}
            />
            <LengthField
              label="Space between those"
              value={m.acrossGap}
              min={0}
              max={50}
              disabled={m.across < 2}
              onValue={(acrossGap) => media({ acrossGap })}
            />
          </div>
        ) : (
          <div className="grid grid-cols-2 gap-3">
            <LengthField label="Sheet width" value={m.pageW} min={20} max={1000} onValue={(pageW) => media({ pageW })} />
            <LengthField label="Sheet height" value={m.pageH} min={20} max={1000} onValue={(pageH) => media({ pageH })} />
            <NumberField label="Labels across" value={m.cols} min={1} max={50} places={0} onValue={(n) => media({ cols: Math.round(n) })} />
            <NumberField label="Labels down" value={m.rows} min={1} max={100} places={0} onValue={(n) => media({ rows: Math.round(n) })} />
            <LengthField label="Left edge to first label" value={m.left} min={0} max={200} onValue={(left) => media({ left })} />
            <LengthField label="Top edge to first label" value={m.top} min={0} max={200} onValue={(top) => media({ top })} />
            <LengthField label="Label to label, across" value={m.pitchX} min={1} max={500} onValue={(pitchX) => media({ pitchX })} />
            <LengthField label="Label to label, down" value={m.pitchY} min={1} max={500} onValue={(pitchY) => media({ pitchY })} />
          </div>
        )}
      </div>
      <div className="bench grid min-w-0 flex-1 place-items-center">
        <svg
          role="img"
          aria-label="Preview of the size"
          width={f.width}
          height={f.height}
          viewBox={`0 0 ${view.w} ${view.h}`}
          className="label-shadow overflow-visible"
        >
          {m.type === "sheet" && <rect width={m.pageW} height={m.pageH} fill="#f6efe2" />}
          {spots.map(([x, y], i) => (
            <path
              key={i}
              d={drawn.data}
              transform={`translate(${x} ${y})`}
              fill="#fff"
              fillRule="evenodd"
              stroke="#ab9672"
              strokeWidth={0.8 / f.k}
            />
          ))}
        </svg>
        <p className="press num absolute bottom-3 text-[16px]">{size(s.w, s.h, u)}</p>
      </div>
    </Dialog>
  );
}
