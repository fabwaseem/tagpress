// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconAlertTriangle, IconChevronDown, IconChevronLeft, IconChevronRight, IconCircleCheck, IconCircleX } from "@tabler/icons-react";
import clsx from "clsx";
import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useDesigns, useTables } from "@/app/query";
import { fail, go, runJob, say, setting, useApp, useUnits } from "@/app/store";
import { fitted, LabelView } from "@/components/LabelView";
import { Button, Choice, IconButton, NumberField, Segments, Toggle } from "@/components/ui/controls";
import { Menu } from "@/components/ui/overlays";
import {
  type AppError,
  type Design,
  type Fact,
  type Finding,
  type Food,
  ipc,
  isAppError,
  type Obj,
  type Proof,
  type Request,
  type Role,
  type Worn,
} from "@/lib/ipc";
import { jobNumber } from "@/lib/job";
import { open, save as saveAs } from "@/lib/pick";
import { change, openDesign, select, step, undo, useEditor } from "../designer/editor";
import { Section } from "../designer/Inspector";
import { fileName, newLabel, openPrint, plural, requestFor } from "../library/actions";
import { Center } from "../library/LibraryScreen";
import { HARMS, Wear } from "./Wear";

export const ROLES: Record<Role, string> = {
  name: "Name",
  ingredients: "Ingredients",
  contains: "Allergen line",
  quantity: "Net quantity",
  date: "Date",
  maker: "Maker and address",
  storage: "Storage",
  lot: "Batch or lot",
  strength: "Alcohol",
  nutrition: "Nutrition",
};
const home = (): Food["market"] => (navigator.language === "en-US" ? "us" : navigator.language === "en-GB" ? "uk" : "eu");

/** `row` looks at one record only, as it stands in the whole job, so that its counters are right. */
function useProof(r: Request | null, wear: boolean, wait: number, row: number | null = null) {
  const [proof, setProof] = useState<Proof | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  const key = JSON.stringify([r, row]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key says it all
  useEffect(() => {
    if (!r) {
      setProof(null);
      setBusy(false);
      return;
    }
    const id = jobNumber();
    let live = true;
    setBusy(true);
    const t = setTimeout(() => {
      ipc
        .proof(r, row ?? 0, row !== null, wear, id, (p) => live && setNote(`${p.note}, ${p.done} of ${p.total}`))
        .then(
          (p) => {
            if (!live) return;
            setProof(p);
            setError(null);
          },
          (e) =>
            live && setError(isAppError(e) ? e : { code: "internal", message: "This label could not be checked.", hint: "Try again." }),
        )
        .finally(() => {
          if (!live) return;
          setBusy(false);
          setNote("");
        });
    }, wait);
    return () => {
      live = false;
      clearTimeout(t);
      ipc.stop(id).catch(() => {});
    };
  }, [key]);
  return { proof, error, busy, note };
}

export function CheckScreen() {
  const designs = useDesigns();
  const wanted = useApp((s) => s.settings.design);
  const design = useEditor((s) => s.design);
  const list = designs.data ?? [];
  const found = list.find((d) => d.design.id === wanted)?.design ?? list[0]?.design;
  // The check works on the open label, so that every correction can be undone there.
  useEffect(() => {
    if (!design && found) openDesign(found, false);
  }, [design, found]);
  if (designs.isPending || (found && !design)) return <div className="flex-1" />;
  if (!design)
    return (
      <Center
        title="Nothing to check yet"
        text="Make a label first. Then this page tells you what a shopper, a scanner or an inspector would trip over."
      >
        <Button tone="main" onClick={() => go("labels")}>
          See ready-made labels
        </Button>
        <Button onClick={newLabel}>Start from a blank label</Button>
      </Center>
    );
  return <Bench key={design.id} d={design} all={list.map((x) => x.design)} />;
}

/** Page Up and Page Down go through the records, as in the designer. */
function useRowKeys() {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (useApp.getState().dialog || (e.key !== "PageDown" && e.key !== "PageUp")) return;
      e.preventDefault();
      step(e.key === "PageDown" ? 1 : -1);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);
}

type Item = Finding & { n?: number };
function Bench({ d, all }: { d: Design; all: Design[] }) {
  const { ids, at, label } = useEditor();
  useRowKeys();
  const tables = useTables().data;
  const table = tables?.find((t) => t.id === d.table);
  const base = requestFor(d);
  const whole = useProof(base, false, 250);
  const worn = useProof(d.objects.some((o) => o.type === "barcode") ? base : null, true, 700);
  const here = useProof(base, false, 120, at);
  const p = whole.proof;
  const mine = here.proof?.found ?? [];
  const [lit, setLit] = useState<string | null>(null);
  const [photo, setPhoto] = useState<{ kind: string; text: string; rows: number[] }[] | null>(null);

  // Things on this label come first and carry a number, which the label carries too.
  const items: Item[] = (p?.found ?? []).map((f) => ({
    ...f,
    ...(mine.find((m) => m.code === f.code && m.object === f.object) ?? {}),
    count: f.count,
    rows: f.rows,
  }));
  let n = 0;
  for (const i of items) if (i.object && mine.some((m) => m.code === i.code && m.object === i.object)) i.n = ++n;
  // A code that dies from one kind of light damage is worth a word before it is on a hundred jars.
  const weak = (!worn.error && worn.proof?.codes.filter((c) => c.grade === "weak")) || [];
  const must = items.filter((i) => i.weight === "must").length + (p?.groups.filter((g) => g.level === "stop").length ?? 0);
  const look = items.length + (p?.groups.length ?? 0) - must + (p?.changes.length ? 1 : 0) + weak.length;
  const total = Math.max(1, ids.length);
  const toRow = (row: number) => step(0, row - 1);
  const apply = (objects: Obj[], what: string) => {
    change((x) => ({ ...x, objects: x.objects.map((o) => objects.find((n) => n.id === o.id) ?? o) }));
    say({ tone: "ok", title: what, action: { label: "Undo", run: undo } });
  };
  const show = (object: string | null) => {
    if (!object) return;
    go("design");
    select([object]);
  };
  const sheet = async () => {
    const path = await saveAs({
      title: "Save the check as PDF",
      defaultPath: `${fileName(d.name)} check.pdf`,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (!path) return;
    const ok = await runJob("Writing the check", (job, tick) => ipc.proofSheet(base, at, path, job, tick).then(() => true));
    if (ok)
      say({ tone: "ok", title: "Saved the check.", action: { label: "Show in folder", run: () => ipc.showInFolder(path).catch(fail) } });
  };
  const readPhoto = async () => {
    const path = await open({
      title: "Choose a photo or scan of a printed label",
      filters: [{ name: "Photo", extensions: ["jpg", "jpeg", "png", "webp", "bmp"] }],
    });
    if (typeof path !== "string") return;
    const got = await runJob("Reading the photo", () => ipc.readPhoto(path, base));
    if (got) setPhoto(got);
  };

  return (
    <div className="flex min-h-0 flex-1">
      <aside aria-label="What the label is for" className="flex w-[280px] shrink-0 flex-col overflow-y-auto border-r border-line">
        <Section title="Label">
          <Choice
            bare
            label="Label to check"
            value={d.id}
            options={all.map((x) => ({ value: x.id, label: x.name }))}
            onValue={(id) => {
              const next = all.find((x) => x.id === id);
              setting("design", id);
              if (next) openDesign(next, false);
            }}
          />
          {d.table === "sample-pantry" && d.food && (
            <p className="text-sm text-ink-2">The sample table holds one mistake on purpose, so you can see how it is reported.</p>
          )}
        </Section>
        <FoodPart d={d} facts={here.proof?.facts ?? []} />
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <Stage d={d} items={items} lit={lit} onLit={setLit} title={table ? `Row ${at + 1}` : d.name}>
          {label && <LabelView label={label} paper={d.paper} width={100} title={`${d.name}, row ${at + 1}`} />}
        </Stage>
        {ids.length > 1 && (
          <div className="flex h-10 shrink-0 items-center gap-1 border-t border-line bg-card px-3">
            <IconButton
              icon={IconChevronLeft}
              label="Previous record"
              keys="Page Up"
              side="top"
              disabled={at === 0}
              onClick={() => step(-1)}
            />
            <span className="press num min-w-28 text-center text-[16px]">
              Row {at + 1} of {total}
            </span>
            <IconButton
              icon={IconChevronRight}
              label="Next record"
              keys="Page Down"
              side="top"
              disabled={at >= total - 1}
              onClick={() => step(1)}
            />
          </div>
        )}
        {!worn.proof && worn.busy && (
          <section aria-label="Barcode after damage" className="on-bar h-[148px] shrink-0 bg-bar px-4 pt-3 text-on-bar">
            <h2 className="press text-[17px]">Wearing out your barcode</h2>
            <p className="num mt-1 text-on-bar-2">
              {worn.note || "Smudging, scratching and fading a copy, to see when it stops scanning."}
            </p>
          </section>
        )}
        {worn.proof && worn.proof.codes.length > 0 && !worn.error && (
          <Wear
            codes={worn.proof.codes}
            pictures={worn.proof.pictures}
            busy={worn.busy}
            many={worn.proof.records > 1}
            name={(c: Worn) => d.objects.find((o) => o.id === c.object)?.name || c.kind}
            onBetter={(c) => c.better && apply([c.better.object], `Changed the barcode: ${c.better.note}.`)}
          />
        )}
      </div>

      <aside aria-label="What was found" className="flex w-[336px] shrink-0 flex-col border-l border-line">
        <Verdict must={must} look={look} p={p} busy={whole.busy} note={whole.note} error={whole.error} many={!!d.table} />
        <div className="min-h-0 flex-1 overflow-y-auto">
          {photo && <PhotoResult found={photo} onClose={() => setPhoto(null)} />}
          <ul className={clsx("transition-opacity duration-120", whole.busy && p && "opacity-60")}>
            {p?.changes.length ? (
              <Row weight="look" title="Allergens changed since your last print">
                <p>Labels already printed for these are out of date.</p>
                <ul className="mt-1 flex flex-col gap-1">
                  {p.changes.slice(0, 6).map((c) => (
                    <li key={c.row}>
                      <Jump onClick={() => toRow(c.row)}>{c.name}</Jump>
                      {c.added.length > 0 && <strong className="font-semibold"> now holds {c.added.join(", ")}.</strong>}
                      {c.gone.length > 0 && ` No longer holds ${c.gone.join(", ")}.`}{" "}
                      <span className="num">
                        Printed {new Date(c.at * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "long" })}.
                      </span>
                    </li>
                  ))}
                  {p.changes.length > 6 && <li>And {p.changes.length - 6} more.</li>}
                </ul>
              </Row>
            ) : null}
            {items.map((f) => (
              <Row
                key={`${f.code}${f.object}${f.title}`}
                weight={f.weight}
                n={f.n}
                lit={!!f.object && lit === f.object}
                onLit={(on) => setLit(on ? f.object : null)}
                title={f.title}
                onTitle={f.object ? () => show(f.object) : undefined}
              >
                <p>{f.detail}</p>
                {d.table && <Rows count={f.count} rows={f.rows} onRow={toRow} />}
                <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1.5">
                  {f.fix && (
                    <Button className="h-7" onClick={() => f.fix && apply(f.fix.objects, `Done: ${f.fix.label.toLowerCase()}.`)}>
                      {f.fix.label}
                    </Button>
                  )}
                  {f.source && <Jump onClick={() => f.source && ipc.openSource(f.source.id).catch(fail)}>{f.source.label}</Jump>}
                </div>
              </Row>
            ))}
            {weak.map((c) => (
              <Row
                key={`weak${c.object}`}
                weight="look"
                title={`${d.objects.find((o) => o.id === c.object)?.name || c.kind} is a weak barcode`}
                onTitle={() => show(c.object)}
                lit={lit === c.object}
                onLit={(on) => setLit(on ? c.object : null)}
              >
                <p>
                  It reads now, but one light fault can stop it:{" "}
                  {c.trials
                    .filter((t) => !t.survived)
                    .map((t) => HARMS[t.harm].toLowerCase())
                    .join(", ")}
                  . {!c.better && "Give it more room, or shorten what it says."}
                </p>
                {c.better && (
                  <Button
                    className="mt-1.5 h-7"
                    onClick={() => c.better && apply([c.better.object], `Changed the barcode: ${c.better.note}.`)}
                  >
                    Make it stronger
                  </Button>
                )}
              </Row>
            ))}
            {p?.groups.map((g) => (
              <Row
                key={`${g.code}${g.object}`}
                weight={g.level === "stop" ? "must" : "look"}
                title={g.message}
                onTitle={g.object ? () => show(g.object) : undefined}
                lit={!!g.object && lit === g.object}
                onLit={(on) => setLit(on ? g.object : null)}
              >
                <p>{g.hint}</p>
                {d.table && <Rows count={g.count} rows={g.rows} onRow={toRow} />}
              </Row>
            ))}
          </ul>
          {p && !items.length && !weak.length && !p.groups.length && !p.changes.length && (
            <p className="px-4 py-3 text-ink-2">
              {d.food
                ? "Everything the rules name was found, and it is large enough to read."
                : "Nothing on this label is in the way of printing it."}
              {!d.food && " If it goes on food, say so on the left for a closer look."}
            </p>
          )}
          <p className="border-t border-line px-4 py-3 text-sm text-ink-2">
            Tagpress reads your label; it does not know your recipe or your local rules. This is not legal advice. Ask your food authority
            when in doubt.
          </p>
        </div>
        <div className="flex flex-wrap gap-2 border-t border-line p-3">
          <Button tone="main" big className="flex-1" onClick={() => openPrint(d.id)}>
            Go to Print
          </Button>
          <Menu
            align="end"
            side="top"
            items={[
              { label: "Save this check as PDF", run: sheet },
              { label: "Check a photo of the printed label", run: readPhoto },
            ]}
          >
            <button
              type="button"
              className="press flex h-10 items-center gap-1.5 rounded border border-line-2 bg-field px-3 text-[16px] hover:bg-hover active:bg-press"
            >
              More
              <IconChevronDown size={16} />
            </button>
          </Menu>
        </div>
      </aside>
    </div>
  );
}

const Jump = ({ onClick, children }: { onClick: () => void; children: ReactNode }) => (
  <button type="button" onClick={onClick} className="min-h-6 text-left underline decoration-line-2 underline-offset-2 hover:decoration-ink">
    {children}
  </button>
);
function Rows({ count, rows, onRow }: { count: number; rows: number[]; onRow: (n: number) => void }) {
  return (
    <p className="num mt-1">
      On {plural(count, "label")}, row{" "}
      {rows.map((r, i) => (
        <span key={r}>
          {i > 0 && ", "}
          <Jump onClick={() => onRow(r)}>{r}</Jump>
        </span>
      ))}
      {count > rows.length && " and more"}
    </p>
  );
}

function Flag({ n, must, small }: { n: number; must: boolean; small?: boolean }) {
  return (
    <span
      aria-hidden
      className={clsx(
        "press num grid shrink-0 place-items-center rounded-sm border-2 border-[#17130e] leading-none",
        small ? "h-[18px] min-w-[18px] text-xs" : "h-[21px] min-w-[21px] text-sm",
        must ? "bg-[#17130e] text-[#ffcf00]" : "bg-[#fffdf8] text-[#17130e]",
      )}
    >
      {n}
    </span>
  );
}

function Row({
  weight,
  n,
  title,
  onTitle,
  lit,
  onLit,
  children,
}: {
  weight: "must" | "look";
  n?: number;
  title: string;
  onTitle?: () => void;
  lit?: boolean;
  onLit?: (on: boolean) => void;
  children: ReactNode;
}) {
  const I = weight === "must" ? IconCircleX : IconAlertTriangle;
  return (
    <li
      onPointerEnter={() => onLit?.(true)}
      onPointerLeave={() => onLit?.(false)}
      onFocus={() => onLit?.(true)}
      onBlur={() => onLit?.(false)}
      className={clsx("selectable flex gap-2.5 border-b border-line px-4 py-3 transition-colors duration-100", lit && "bg-hover")}
    >
      <span className="flex w-[22px] shrink-0 justify-center pt-px">
        {n ? <Flag n={n} must={weight === "must"} /> : <I size={19} className={weight === "must" ? "text-stop" : ""} />}
      </span>
      <div className="min-w-0 flex-1">
        <h3 className="font-semibold">
          <span className="sr-only">{weight === "must" ? "To put right: " : "To look at: "}</span>
          {onTitle ? (
            <button
              type="button"
              title="Show it on the label"
              onClick={onTitle}
              className="text-left hover:underline hover:underline-offset-2"
            >
              {title}
            </button>
          ) : (
            title
          )}
        </h3>
        <div className="mt-0.5 text-sm text-ink-2">{children}</div>
      </div>
    </li>
  );
}

function Verdict({
  must,
  look,
  p,
  busy,
  note,
  error,
  many,
}: {
  must: number;
  look: number;
  p: Proof | null;
  busy: boolean;
  note: string;
  error: AppError | null;
  many: boolean;
}) {
  return (
    <div role="status" className="border-b border-line px-4 py-3">
      <h1 className="flex items-center gap-2">
        {p && !must && !error && <IconCircleCheck size={24} className="shrink-0 text-good" />}
        <span className="press text-xl">
          {error
            ? "Cannot check this yet"
            : !p
              ? "Checking"
              : must
                ? `${plural(must, "thing")} to put right`
                : look
                  ? "Fit to print, have a look"
                  : "Fit to print"}
        </span>
      </h1>
      <p className="num mt-0.5 text-sm text-ink-2">
        {error
          ? `${error.message} ${error.hint}`
          : busy || !p
            ? note || "Reading the label"
            : `${many ? plural(p.looked, "label") : "This label"} looked at${p.scanned ? `, ${plural(p.scanned, "barcode")} read` : ""}.${must && look ? ` ${look} more to consider.` : ""}`}
      </p>
    </div>
  );
}

function PhotoResult({ found, onClose }: { found: { kind: string; text: string; rows: number[] }[]; onClose: () => void }) {
  const known = found.filter((f) => f.rows.length);
  return (
    <div role="status" className="border-b border-line bg-field px-4 py-3">
      <div className="flex items-start justify-between gap-3">
        <h2 className="press text-[17px]">
          {!found.length
            ? "No barcode could be read"
            : known.length === found.length
              ? "The print reads correctly"
              : "A code does not match"}
        </h2>
        <Jump onClick={onClose}>Close</Jump>
      </div>
      {!found.length && (
        <p className="text-sm text-ink-2">Take the photo straight on, in good light, with the barcode filling most of it.</p>
      )}
      <ul className="selectable mt-1 flex flex-col gap-1.5">
        {found.map((f) => (
          <li key={f.kind + f.text} className="flex gap-2">
            {f.rows.length ? (
              <IconCircleCheck size={17} className="mt-0.5 shrink-0 text-good" />
            ) : (
              <IconCircleX size={17} className="mt-0.5 shrink-0 text-stop" />
            )}
            <span className="min-w-0">
              <span className="num block break-all">{f.text}</span>
              <span className="num text-sm text-ink-2">
                {f.rows.length ? `Belongs to row ${f.rows.join(", ")}` : "Is not on any of these labels"}
              </span>
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** The label as large as fits, with numbered flags where something was found. */
function Stage({
  d,
  items,
  lit,
  onLit,
  title,
}: {
  d: Design;
  items: Item[];
  lit: string | null;
  onLit: (id: string | null) => void;
  title: string;
  children?: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState({ w: 400, h: 300 });
  const label = useEditor((s) => s.label);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const o = new ResizeObserver(() => setRoom({ w: el.clientWidth, h: el.clientHeight }));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  const f = fitted(d.stock.w, d.stock.h, room.w - 72, room.h - 64, 14);
  const flagged = new Map<string, Item[]>();
  for (const i of items) if (i.n && i.object) flagged.set(i.object, [...(flagged.get(i.object) ?? []), i]);
  return (
    <div ref={box} className="bench grid min-h-0 flex-1 place-items-center overflow-hidden">
      {label && (
        <div className="relative" style={{ width: f.width, height: f.height }}>
          <LabelView label={label} paper={d.paper} width={f.width} title={title} />
          {[...flagged].map(([id, list]) => {
            const ink = label.pieces.find((x) => x.id === id)?.ink;
            const o = d.objects.find((x) => x.id === id);
            const b = ink ?? (o && [o.x, o.y, o.w, o.h]);
            if (!b) return null;
            const [x = 0, y = 0, w = 0, h = 0] = b;
            return (
              <div
                key={id}
                onPointerEnter={() => onLit(id)}
                onPointerLeave={() => onLit(null)}
                className={clsx(
                  "absolute rounded-sm outline-[#17130e] transition-[outline-offset] duration-120",
                  lit === id ? "outline-2 outline-offset-4" : "outline-1 outline-offset-2 outline-dashed",
                )}
                style={{ left: x * f.k, top: y * f.k, width: w * f.k, height: h * f.k }}
              >
                <span className="absolute top-0 right-full mr-2 flex gap-0.5">
                  {list.map((i) => (
                    <Flag key={i.n} n={i.n ?? 0} must={i.weight === "must"} />
                  ))}
                </span>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

function FoodPart({ d, facts }: { d: Design; facts: Fact[] }) {
  const inches = useUnits() === "in";
  const food = d.food;
  const set = (p: Partial<Food>) => change((x) => (x.food ? { ...x, food: { ...x.food, ...p } } : x), "food");
  const k = inches ? 6.4516 : 1;
  const texts = d.objects.filter((o) => o.type === "text");
  return (
    <>
      <Section title="Food">
        <Toggle
          label="This label goes on food"
          hint={food ? undefined : "Checks allergens, letter height, dates and what is missing."}
          value={!!food}
          onValue={(on) =>
            change((x) => ({ ...x, food: on ? { market: home(), surface: null, small: false, direct: false, roles: {} } : null }))
          }
        />
        {food && (
          <>
            <Segments
              label="Where it is sold"
              value={food.market}
              options={[
                { value: "eu", label: "EU" },
                { value: "uk", label: "UK" },
                { value: "us", label: "USA" },
              ]}
              onValue={(market) => set({ market, direct: market === "uk" && food.direct })}
            />
            <div>
              <NumberField
                label="Largest side of the pack"
                value={(food.surface ?? 0) / k}
                write={(n) => (n ? String(Math.round(n * 10) / 10) : "")}
                min={0}
                max={100000}
                places={1}
                unit={inches ? "in²" : "cm²"}
                onValue={(n) => set({ surface: n > 0 ? n * k : null })}
              />
              <p className="mt-1 text-sm text-ink-2">
                {food.surface
                  ? "Small packs may use smaller letters."
                  : "Height times width. Left empty, the strictest letter height counts."}
              </p>
            </div>
            {food.market !== "us" && (
              <Toggle
                label="Small maker"
                hint="Sold directly or to local shops, in small amounts"
                value={food.small}
                onValue={(small) => set({ small })}
              />
            )}
            {food.market === "uk" && (
              <Toggle
                label="Packed where it is sold"
                hint="Before the shopper picks it, as in a deli"
                value={food.direct}
                onValue={(direct) => set({ direct })}
              />
            )}
          </>
        )}
      </Section>
      {food && facts.length > 0 && (
        <Section title="What the label says">
          <ul className="-mx-3 flex flex-col">
            {facts
              .filter((x) => x.needed || x.state !== "missing")
              .map((x) => (
                <li key={x.role}>
                  <Menu
                    items={[
                      {
                        group: "It is this text",
                        items: texts.map((o) => ({
                          label: o.name || (o.type === "text" ? o.text.slice(0, 40) : ""),
                          run: () => set({ roles: { ...food.roles, [x.role]: o.id } }),
                        })),
                      },
                      "-",
                      { label: "It is on another label of this pack", run: () => set({ roles: { ...food.roles, [x.role]: "elsewhere" } }) },
                      { label: "This food does not need it", run: () => set({ roles: { ...food.roles, [x.role]: "unneeded" } }) },
                      ...(x.chosen
                        ? [
                            {
                              label: "Let Tagpress find it",
                              run: () => {
                                const { [x.role]: _, ...roles } = food.roles;
                                set({ roles });
                              },
                            },
                          ]
                        : []),
                    ]}
                  >
                    <button type="button" className="flex w-full items-start gap-2 px-3 py-1.5 text-left hover:bg-hover">
                      <span className="min-w-0 flex-1">
                        <span className="block text-sm text-ink-2">{ROLES[x.role]}</span>
                        <span className={clsx("line-clamp-2 break-words", x.state === "missing" && "font-semibold text-stop")}>
                          {x.state === "here"
                            ? x.text
                            : x.state === "elsewhere"
                              ? "On another label"
                              : x.state === "unneeded"
                                ? "Not needed"
                                : "Not found"}
                        </span>
                      </span>
                      <IconChevronDown size={15} className="mt-4 shrink-0 text-ink-2" />
                    </button>
                  </Menu>
                </li>
              ))}
          </ul>
        </Section>
      )}
    </>
  );
}
