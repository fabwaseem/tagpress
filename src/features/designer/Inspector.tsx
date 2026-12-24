// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import {
  IconAlertTriangle,
  IconAlignCenter,
  IconAlignLeft,
  IconAlignRight,
  IconArrowsHorizontal,
  IconArrowsVertical,
  IconBold,
  IconCircleX,
  IconItalic,
  IconLayoutAlignBottom,
  IconLayoutAlignCenter,
  IconLayoutAlignLeft,
  IconLayoutAlignMiddle,
  IconLayoutAlignRight,
  IconLayoutAlignTop,
  IconLetterCase,
  IconPlus,
  IconRotateClockwise2,
  IconTrash,
} from "@tabler/icons-react";
import clsx from "clsx";
import { type ReactNode, useRef } from "react";
import { useFonts, useTables } from "@/app/query";
import { openDialog, useUnits } from "@/app/store";
import {
  Button,
  Choice,
  ColorField,
  fieldClass,
  IconButton,
  LengthField,
  NumberField,
  type Option,
  Range,
  Segments,
  TextField,
  Toggle,
} from "@/components/ui/controls";
import type { BarcodeKind, Design, ImageKind, Issue, Obj, ShapeKind, SymbolKind, TextKind, When } from "@/lib/ipc";
import { show, size } from "@/lib/units";
import { change, chosen, edit, select, setStock, setTable, settle, useEditor } from "./editor";
import { FieldButton, insertInto } from "./FieldMenu";
import { FIGURES, SYMBOLOGIES, square } from "./kinds";
import { lineUp, spreadOut } from "./menus";

export function Section({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2.5 border-b border-line px-3 py-3 last:border-b-0">
      <div className="flex min-h-5 items-center justify-between">
        <h3 className="press text-[15px]">{title}</h3>
        {action}
      </div>
      {children}
    </section>
  );
}
const patch = (o: Obj, p: Partial<Obj>, merge = "") => edit([o.id], (x) => ({ ...x, ...p }) as Obj, merge && merge + o.id);

export function Inspector() {
  const s = useEditor();
  const sel = chosen(s);
  if (!s.design) return null;
  const one = sel.length === 1 ? sel[0] : undefined;
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
      {one ? <One o={one} /> : sel.length ? <Many sel={sel} /> : <LabelSettings d={s.design} />}
    </div>
  );
}

export function Issues({ list, pick }: { list: Issue[]; pick?: boolean }) {
  return (
    <ul className="flex flex-col gap-2">
      {list.map((i, k) => (
        <li key={k} className="flex gap-2">
          {i.level === "stop" ? (
            <IconCircleX size={17} className="mt-0.5 shrink-0 text-stop" />
          ) : (
            <IconAlertTriangle size={17} className="mt-0.5 shrink-0" />
          )}
          <div className="selectable min-w-0">
            {pick && i.object ? (
              <button
                type="button"
                className="text-left font-medium underline decoration-line-2 underline-offset-2 hover:decoration-ink"
                onClick={() => select([i.object as string])}
              >
                {i.message}
              </button>
            ) : (
              <p className="font-medium">{i.message}</p>
            )}
            <p className="text-sm text-ink-2">{i.hint}</p>
          </div>
        </li>
      ))}
    </ul>
  );
}

function One({ o }: { o: Obj }) {
  const label = useEditor((s) => s.label);
  const mine = label?.issues.filter((i) => i.object === o.id) ?? [];
  return (
    <>
      {o.type === "text" && <TextPart o={o} />}
      {o.type === "barcode" && <CodePart o={o} />}
      {o.type === "shape" && <ShapePart o={o} />}
      {o.type === "image" && <PicturePart o={o} />}
      {o.type === "symbol" && <SymbolPart o={o} />}
      {mine.length > 0 && (
        <Section title="Check this">
          <Issues list={mine} />
        </Section>
      )}
      <PlacePart o={o} />
      <Condition o={o} />
    </>
  );
}

function PlacePart({ o }: { o: Obj }) {
  const set = (p: Partial<Obj>) => patch(o, p, "place");
  return (
    <Section
      title="Size and place"
      action={
        <IconButton
          icon={IconRotateClockwise2}
          label="Turn 90°"
          size={26}
          glyph={16}
          disabled={o.locked}
          onClick={() => patch(o, { rot: (o.rot + 90) % 360 })}
        />
      }
    >
      <div className="grid grid-cols-2 gap-2">
        <LengthField inline="X" label="From the left" value={o.x} min={-500} max={1000} disabled={o.locked} onValue={(x) => set({ x })} />
        <LengthField inline="Y" label="From the top" value={o.y} min={-500} max={1000} disabled={o.locked} onValue={(y) => set({ y })} />
        <LengthField
          inline="W"
          label="Width"
          value={o.w}
          min={0.1}
          max={1000}
          disabled={o.locked}
          onValue={(w) => set(square(o) ? { w, h: w } : { w })}
        />
        <LengthField
          inline="H"
          label="Height"
          value={o.h}
          min={0.1}
          max={1000}
          disabled={o.locked}
          onValue={(h) => set(square(o) ? { w: h, h } : { h })}
        />
      </div>
      <div className="grid grid-cols-[1fr_auto] items-center gap-2">
        <Aligns disabled={o.locked} />
        <NumberField
          bare
          label="Angle"
          unit="°"
          value={o.rot}
          min={-360}
          max={360}
          step={1}
          disabled={o.locked}
          className="w-20"
          onValue={(r) => set({ rot: ((r % 360) + 360) % 360 })}
        />
      </div>
    </Section>
  );
}
function Aligns({ disabled }: { disabled?: boolean }) {
  const b = { size: 26, glyph: 17, disabled };
  return (
    <div className="flex">
      <IconButton {...b} icon={IconLayoutAlignLeft} label="Line up left" onClick={() => lineUp("left")} />
      <IconButton {...b} icon={IconLayoutAlignCenter} label="Center across" onClick={() => lineUp("center")} />
      <IconButton {...b} icon={IconLayoutAlignRight} label="Line up right" onClick={() => lineUp("right")} />
      <IconButton {...b} icon={IconLayoutAlignTop} label="Line up top" onClick={() => lineUp("top")} />
      <IconButton {...b} icon={IconLayoutAlignMiddle} label="Center down" onClick={() => lineUp("middle")} />
      <IconButton {...b} icon={IconLayoutAlignBottom} label="Line up bottom" onClick={() => lineUp("bottom")} />
    </div>
  );
}
function Many({ sel }: { sel: Obj[] }) {
  const colored = sel.filter((o) => o.type === "text" || o.type === "barcode" || o.type === "symbol") as (Obj & { color: string })[];
  const texts = sel.filter((o) => o.type === "text") as (Obj & TextKind)[];
  const ids = sel.map((o) => o.id);
  const same = <T,>(v: T[]) => (v.every((x) => x === v[0]) ? (v[0] ?? null) : null);
  return (
    <>
      <Section title={`${sel.length} objects`}>
        <Aligns />
        <div className="grid grid-cols-2 gap-2">
          <Button icon={IconArrowsHorizontal} disabled={sel.length < 3} onClick={() => spreadOut(false)}>
            Space across
          </Button>
          <Button icon={IconArrowsVertical} disabled={sel.length < 3} onClick={() => spreadOut(true)}>
            Space down
          </Button>
        </div>
      </Section>
      {(colored.length > 0 || texts.length > 0) && (
        <Section title="Together">
          {texts.length > 0 && (
            <NumberField
              label="Type size"
              unit="pt"
              value={same(texts.map((t) => t.size)) ?? 10}
              mixed={same(texts.map((t) => t.size)) === null}
              min={1}
              max={800}
              step={0.5}
              onValue={(size) => edit(ids, (o) => (o.type === "text" ? { ...o, size } : o))}
            />
          )}
          {colored.length > 0 && (
            <ColorField
              label="Colour"
              value={same(colored.map((o) => o.color))}
              onValue={(c) => c && edit(ids, (o) => ("color" in o ? { ...o, color: c } : o), "color")}
            />
          )}
        </Section>
      )}
    </>
  );
}

const WEIGHTS: Record<number, string> = {
  100: "Thin",
  200: "Extra light",
  300: "Light",
  400: "Regular",
  500: "Medium",
  600: "Semi bold",
  700: "Bold",
  800: "Extra bold",
  900: "Black",
};
function useFontOptions(): Option<string>[] {
  const all = useFonts().data ?? [];
  return [...all]
    .sort((a, b) => Number(b.builtIn) - Number(a.builtIn) || a.name.localeCompare(b.name))
    .map((f) => ({ value: f.name, label: f.name, group: f.builtIn ? "Comes with Tagpress" : "On this computer" }));
}
function Data({
  o,
  text,
  label,
  hint,
  set,
  rows,
}: {
  o: Obj;
  text: string;
  label: string;
  hint?: string;
  set: (v: string) => void;
  rows: number;
}) {
  const area = useRef<HTMLTextAreaElement>(null);
  return (
    <div className="flex flex-col gap-1">
      <textarea
        ref={area}
        key={o.id}
        aria-label={label}
        rows={rows}
        value={text}
        spellCheck={false}
        onFocus={settle}
        onBlur={settle}
        onChange={(e) => set(e.target.value)}
        className={clsx(fieldClass, "h-auto resize-y py-1.5 leading-snug")}
      />
      <div className="-ml-1.5 flex items-center justify-between">
        <FieldButton onPick={(t) => insertInto(area.current, text, t, set)} />
      </div>
      {hint && <p className="text-sm text-ink-2">{hint}</p>}
    </div>
  );
}
function TextPart({ o }: { o: Obj & TextKind }) {
  const fonts = useFontOptions();
  const family = useFonts().data?.find((f) => f.name === o.font);
  const drawn = useEditor((s) => s.label?.pieces.find((p) => p.id === o.id)?.size);
  const set = (p: Partial<TextKind>, merge = "") => patch(o, p as Partial<Obj>, merge);
  const heavy = family?.weights.filter((w) => w >= 600)[0];
  const list = fonts.some((f) => f.value === o.font) ? fonts : [{ value: o.font, label: `${o.font} (missing)` }, ...fonts];
  return (
    <Section title="Text">
      <Data
        o={o}
        label="Text"
        text={o.text}
        rows={3}
        set={(text) => set({ text }, "type")}
        hint="Two stars around **words** make them bold."
      />
      <Choice bare label="Font" value={o.font} options={list} onValue={(font) => set({ font })} />
      <div className="grid grid-cols-2 gap-2">
        <Choice
          bare
          label="Weight"
          value={String(o.weight)}
          options={(family?.weights ?? [400, 700]).map((w) => ({ value: String(w), label: WEIGHTS[w] ?? String(w) }))}
          onValue={(w) => set({ weight: Number(w) })}
        />
        <NumberField
          bare
          label="Type size"
          unit="pt"
          value={o.size}
          min={1}
          max={800}
          step={0.5}
          onValue={(size) => set({ size }, "size")}
        />
      </div>
      <div className="flex justify-between gap-2">
        <div className="flex">
          <IconButton
            icon={IconBold}
            label="Bold"
            keys="Ctrl B"
            on={o.weight >= 600}
            onClick={() => set({ weight: o.weight >= 600 ? 400 : (heavy ?? 700) })}
          />
          <IconButton icon={IconItalic} label="Italic" keys="Ctrl I" on={o.italic} onClick={() => set({ italic: !o.italic })} />
          <IconButton icon={IconLetterCase} label="All capitals" on={o.caps} onClick={() => set({ caps: !o.caps })} />
        </div>
        <Segments
          label="Side"
          value={o.align}
          options={[
            { value: "left", label: "Left", icon: IconAlignLeft },
            { value: "center", label: "Center", icon: IconAlignCenter },
            { value: "right", label: "Right", icon: IconAlignRight },
          ]}
          onValue={(align) => set({ align })}
        />
      </div>
      <div className="grid grid-cols-2 gap-2">
        <Choice
          label="If it is too long"
          value={o.fit}
          options={[
            { value: "wrap", label: "Break lines" },
            { value: "shrink", label: "Shrink to fit" },
            { value: "line", label: "One line, shrink" },
          ]}
          onValue={(fit) => set({ fit })}
        />
        <Choice
          label="In its box"
          value={o.valign}
          options={[
            { value: "top", label: "Top" },
            { value: "middle", label: "Middle" },
            { value: "bottom", label: "Bottom" },
          ]}
          onValue={(valign) => set({ valign })}
        />
        <NumberField
          label="Line height"
          value={o.leading}
          min={0.5}
          max={4}
          step={0.05}
          onValue={(leading) => set({ leading }, "leading")}
        />
        <NumberField
          label="Letter spacing"
          value={o.tracking}
          min={-200}
          max={2000}
          step={5}
          onValue={(tracking) => set({ tracking }, "tracking")}
        />
      </div>
      {o.fit !== "wrap" && drawn && drawn < o.size - 0.05 && (
        <p className="num text-sm text-ink-2">Shrunk to {drawn.toFixed(1)} pt on this label.</p>
      )}
      <ColorField label="Colour" value={o.color} onValue={(c) => c && set({ color: c }, "color")} />
    </Section>
  );
}

function CodePart({ o }: { o: Obj & BarcodeKind }) {
  const u = useUnits();
  const piece = useEditor((s) => s.label?.pieces.find((p) => p.id === o.id));
  const dpi = useEditor((s) => s.design?.dpi ?? 300);
  const set = (p: Partial<BarcodeKind>, merge = "") => patch(o, p as Partial<Obj>, merge);
  const kind = SYMBOLOGIES[o.symbology];
  const bar = piece?.bar;
  const flat = square(o);
  const width = (w: number) => patch(o, flat ? { w, h: w } : o.rot % 180 === 0 ? { w } : { w });
  return (
    <Section title="Barcode">
      <Choice
        bare
        label="Kind of barcode"
        value={o.symbology}
        options={(Object.keys(SYMBOLOGIES) as BarcodeKind["symbology"][]).map((v) => ({
          value: v,
          label: SYMBOLOGIES[v].name,
          note: SYMBOLOGIES[v].use,
        }))}
        onValue={(symbology) => {
          const to = SYMBOLOGIES[symbology];
          // Sample data moves along; the user's own data stays.
          const mine = o.data !== kind.sample;
          const nowFlat = ["qr", "datamatrix", "gs1datamatrix"].includes(symbology);
          patch(o, {
            symbology,
            data: mine ? o.data : to.sample,
            ...(nowFlat !== flat ? { w: to.w, h: to.h } : { w: Math.max(o.w, nowFlat ? o.w : Math.min(to.w, o.w)) }),
          } as Partial<Obj>);
        }}
      />
      <Data o={o} label="Barcode data" text={o.data} rows={2} set={(data) => set({ data }, "type")} hint={kind.hint} />
      {bar && (
        <div className="rounded border border-line bg-field p-2">
          <p className="selectable num break-all">
            <span className="text-ink-2">Scans as </span>
            {bar.reads.replaceAll("\u001d", "·")}
          </p>
          <div className="mt-1.5 flex items-center justify-between gap-2">
            <span className="num text-sm text-ink-2">
              {flat ? "Square" : "Thinnest bar"} {show(bar.module, u)} {u}, {bar.moduleDots} {bar.moduleDots === 1 ? "dot" : "dots"}
            </span>
            {piece?.widths && (
              <span className="flex">
                <Button
                  className="h-6 rounded-r-none px-2"
                  aria-label="Thinner bars"
                  disabled={o.locked || bar.moduleDots <= 1}
                  onClick={() => width(piece.widths?.[0] ?? o.w)}
                >
                  −
                </Button>
                <Button
                  className="h-6 rounded-l-none border-l-0 px-2"
                  aria-label="Thicker bars"
                  disabled={o.locked}
                  onClick={() => width(piece.widths?.[1] ?? o.w)}
                >
                  +
                </Button>
              </span>
            )}
          </div>
        </div>
      )}
      <div className="grid grid-cols-2 gap-2">
        <Choice
          label="Numbers"
          value={o.human}
          options={[
            { value: "below", label: "Below" },
            { value: "above", label: "Above" },
            { value: "none", label: "None" },
          ]}
          onValue={(human) => set({ human })}
        />
        <NumberField
          label="Their size"
          unit="pt"
          value={o.humanSize}
          min={3}
          max={72}
          step={0.5}
          disabled={o.human === "none"}
          onValue={(humanSize) => set({ humanSize }, "hs")}
        />
      </div>
      {o.symbology === "qr" && (
        <Choice
          label="If it gets damaged"
          value={o.ecc}
          options={[
            { value: "L", label: "Little repair, larger squares" },
            { value: "M", label: "Normal repair" },
            { value: "Q", label: "Strong repair" },
            { value: "H", label: "Strongest repair, smaller squares" },
          ]}
          onValue={(ecc) => set({ ecc })}
        />
      )}
      {(o.symbology === "itf14" || o.symbology === "itf") && (
        <Toggle label="Frame bars" hint="Solid bars above and below, for cartons." value={o.bearer} onValue={(bearer) => set({ bearer })} />
      )}
      <ColorField label="Colour" value={o.color} onValue={(c) => c && set({ color: c }, "color")} />
      <p className="num text-sm text-ink-2">Drawn for a {dpi} dpi printer. Printing uses the real one.</p>
    </Section>
  );
}

function ShapePart({ o }: { o: Obj & ShapeKind }) {
  const set = (p: Partial<ShapeKind>, merge = "") => patch(o, p as Partial<Obj>, merge);
  const line = o.shape === "line";
  return (
    <Section title="Shape">
      <Choice
        bare
        label="Shape"
        value={o.shape}
        options={(Object.keys(FIGURES) as (keyof typeof FIGURES)[]).map((v) => ({ value: v, label: FIGURES[v] }))}
        onValue={(shape) => set(shape === "line" ? { shape, stroke: o.stroke ?? o.fill ?? "#16130f" } : { shape })}
      />
      <div className="grid grid-cols-2 gap-2">
        {!line && (
          <ColorField
            label="Fill"
            value={o.fill}
            none="No fill"
            onValue={(fill) => set({ fill, ...(fill === null && !o.stroke ? { stroke: "#16130f" } : {}) }, "fill")}
          />
        )}
        <ColorField
          label={line ? "Colour" : "Outline"}
          value={o.stroke}
          none={line ? undefined : "No outline"}
          onValue={(stroke) => set({ stroke, ...(stroke === null && !o.fill ? { fill: "#16130f" } : {}) }, "stroke")}
        />
        <LengthField
          label="Thickness"
          value={o.strokeW}
          min={0.05}
          max={50}
          step={0.1}
          disabled={!o.stroke}
          onValue={(strokeW) => set({ strokeW }, "sw")}
        />
        {o.shape === "rect" && (
          <LengthField label="Corners" value={o.radius} min={0} max={100} onValue={(radius) => set({ radius }, "radius")} />
        )}
      </div>
      <Toggle label="Dashed" value={o.dash} disabled={!o.stroke} onValue={(dash) => set({ dash })} />
    </Section>
  );
}
function PicturePart({ o }: { o: Obj & ImageKind }) {
  const mono = useEditor((s) => s.design?.mono);
  const set = (p: Partial<ImageKind>, merge = "") => patch(o, p as Partial<Obj>, merge);
  return (
    <Section title="Picture">
      <Button onClick={() => openDialog({ kind: "pictures", done: (asset) => set({ asset }) })}>Change picture</Button>
      <Choice
        label="In its box"
        value={o.fit}
        options={[
          { value: "contain", label: "Show all of it" },
          { value: "cover", label: "Fill the box" },
          { value: "stretch", label: "Stretch" },
        ]}
        onValue={(fit) => set({ fit })}
      />
      <Choice
        label="On black-only printers"
        value={o.tone}
        options={[
          { value: "dots", label: "Fine dots, for photos" },
          { value: "solid", label: "Solid black, for logos" },
        ]}
        onValue={(tone) => set({ tone })}
      />
      {o.tone === "solid" && (
        <Range
          label="How much turns black"
          value={o.threshold}
          min={10}
          max={245}
          show={(n) => `${Math.round((n / 255) * 100)}%`}
          onValue={(threshold) => set({ threshold }, "threshold")}
        />
      )}
      {!mono && <p className="text-sm text-ink-2">Turn on “Black only” for the label to see how a thermal printer draws it.</p>}
    </Section>
  );
}
function SymbolPart({ o }: { o: Obj & SymbolKind }) {
  const set = (p: Partial<SymbolKind>, merge = "") => patch(o, p as Partial<Obj>, merge);
  return (
    <Section title="Symbol">
      <Button onClick={() => openDialog({ kind: "symbols", done: (symbol) => set({ symbol }) })}>Change symbol</Button>
      <Range
        label="Line weight"
        value={o.heft}
        min={0.4}
        max={2}
        step={0.1}
        show={(n) => `${Math.round(n * 100)}%`}
        onValue={(heft) => set({ heft }, "heft")}
      />
      <ColorField label="Colour" value={o.color} onValue={(c) => c && set({ color: c }, "color")} />
    </Section>
  );
}

const TESTS: Option<When["rules"][number]["op"]>[] = [
  { value: "is", label: "is" },
  { value: "not", label: "is not" },
  { value: "contains", label: "contains" },
  { value: "above", label: "is above" },
  { value: "below", label: "is below" },
  { value: "filled", label: "is filled in" },
  { value: "empty", label: "is empty" },
];
function Condition({ o }: { o: Obj }) {
  const columns = useEditor((s) => s.columns);
  const w = o.when;
  const set = (when: When | null, merge = "") => patch(o, { when }, merge);
  if (!w)
    return (
      <Section title="Condition">
        <Button
          tone="quiet"
          icon={IconPlus}
          className="-ml-1.5 self-start px-1.5"
          disabled={!columns.length}
          onClick={() => set({ all: true, rules: [{ field: columns[0] ?? "", op: "filled", value: "" }] })}
        >
          Only show it sometimes
        </Button>
        {!columns.length && <p className="text-sm text-ink-2">Choose a table for this label first.</p>}
      </Section>
    );
  const rule = (i: number, p: Partial<When["rules"][number]>, merge = "") =>
    set({ ...w, rules: w.rules.map((r, k) => (k === i ? { ...r, ...p } : r)) }, merge);
  return (
    <Section
      title="Show it only if"
      action={<IconButton icon={IconTrash} label="Always show it" size={26} glyph={16} onClick={() => set(null)} />}
    >
      {w.rules.length > 1 && (
        <Segments
          label="How the rules join"
          value={w.all ? "all" : "any"}
          options={[
            { value: "all", label: "All are true" },
            { value: "any", label: "Any is true" },
          ]}
          onValue={(v) => set({ ...w, all: v === "all" })}
        />
      )}
      {w.rules.map((r, i) => (
        <div key={i} className="flex flex-col gap-1.5 rounded border border-line p-2">
          <div className="flex gap-1.5">
            <Choice
              bare
              label="Column"
              className="flex-1"
              value={r.field}
              options={[...new Set([...columns, r.field])].map((c) => ({ value: c, label: c }))}
              onValue={(field) => rule(i, { field })}
            />
            {w.rules.length > 1 && (
              <IconButton
                icon={IconTrash}
                label="Remove this rule"
                glyph={15}
                onClick={() => set({ ...w, rules: w.rules.filter((_, k) => k !== i) })}
              />
            )}
          </div>
          <div className="flex gap-1.5">
            <Choice bare label="Test" className="flex-1" value={r.op} options={TESTS} onValue={(op) => rule(i, { op })} />
            {r.op !== "empty" && r.op !== "filled" && (
              <TextField bare label="Value" className="flex-1" value={r.value} onValue={(value) => rule(i, { value }, `rule${i}`)} />
            )}
          </div>
        </div>
      ))}
      <Button
        tone="quiet"
        icon={IconPlus}
        className="-ml-1.5 self-start px-1.5"
        onClick={() => set({ ...w, rules: [...w.rules, { field: columns[0] ?? "", op: "is", value: "" }] })}
      >
        Add a rule
      </Button>
    </Section>
  );
}

const DPI: Option<string>[] = [
  { value: "203", label: "203 dpi", note: "most thermal printers" },
  { value: "300", label: "300 dpi", note: "finer thermal printers" },
  { value: "600", label: "600 dpi", note: "office printers" },
];
function LabelSettings({ d }: { d: Design }) {
  const u = useUnits();
  const tables = useTables().data ?? [];
  const issues = useEditor((s) => s.label?.issues) ?? [];
  const sizeDialog = () =>
    openDialog({
      kind: "size",
      stock: d.stock,
      done: (stock) => {
        const other = Math.abs(stock.w - d.stock.w) > 0.5 || Math.abs(stock.h - d.stock.h) > 0.5;
        if (!other || !d.objects.length) return setStock(stock, false);
        openDialog({
          kind: "ask",
          title: "Resize what is on the label?",
          text: "The new label has another size. Objects can grow or shrink with it, or stay as they are.",
          yes: "Resize objects too",
          no: "Keep their size",
          run: () => setStock(stock, true),
          otherwise: () => setStock(stock, false),
        });
      },
    });
  return (
    <>
      <Section title="Label">
        <button
          type="button"
          onClick={sizeDialog}
          className="flex items-center justify-between gap-3 rounded border border-line-2 bg-field px-2.5 py-2 text-left hover:bg-hover active:bg-press"
        >
          <span className="min-w-0">
            <span className="num block font-medium">{size(d.stock.w, d.stock.h, u)}</span>
            <span className="block truncate text-sm text-ink-2">
              {[d.stock.vendor, d.stock.code, d.stock.name].filter(Boolean).join(" ")}
            </span>
          </span>
          <span className="text-sm underline underline-offset-2">Change</span>
        </button>
        <Choice
          label="Records come from"
          value={d.table ?? "-"}
          options={[
            { value: "-", label: "Nothing, it is always the same" },
            ...tables.map((t) => ({ value: t.id, label: t.name, note: `${t.rows}` })),
          ]}
          onValue={(t) => setTable(t === "-" ? null : t)}
        />
        <Choice
          label="Drawn for"
          value={String(d.dpi)}
          options={DPI.some((x) => x.value === String(d.dpi)) ? DPI : [...DPI, { value: String(d.dpi), label: `${d.dpi} dpi` }]}
          onValue={(v) => change((x) => ({ ...x, dpi: Number(v) }))}
        />
        <Toggle
          label="Black only"
          hint="Shows the label as a thermal printer makes it."
          value={d.mono}
          onValue={(mono) => change((x) => ({ ...x, mono }))}
        />
        <ColorField
          label="Colour of the blank label (not printed)"
          value={d.paper}
          onValue={(c) => c && change((x) => ({ ...x, paper: c }), "paper")}
        />
      </Section>
      <Section title={issues.length ? "Check before printing" : "Checks"}>
        {issues.length ? (
          <Issues list={issues} pick />
        ) : (
          <p className="text-ink-2">
            {d.objects.length
              ? "Nothing wrong with this label. Barcodes have their clear space and everything is inside the cut."
              : "Nothing on the label yet."}
          </p>
        )}
      </Section>
    </>
  );
}
