// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Popover as P } from "@base-ui/react/popover";
import { IconBraces, IconPlus } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useCounters } from "@/app/query";
import { openDialog } from "@/app/store";
import { Button, Choice, NumberField, type Option, TextField } from "@/components/ui/controls";
import { ipc } from "@/lib/ipc";
import { useEditor } from "./editor";

type As = "plain" | "price" | "date" | "later" | "upper" | "title" | "allergens" | "pad" | "number" | "prefix";
const FORMATS: Option<As>[] = [
  { value: "plain", label: "As it is" },
  { value: "price", label: "Price" },
  { value: "number", label: "Number with decimals" },
  { value: "date", label: "Date" },
  { value: "later", label: "Date, some time later" },
  { value: "upper", label: "CAPITALS" },
  { value: "title", label: "Title Case" },
  { value: "allergens", label: "Allergens in bold" },
  { value: "pad", label: "Zeros in front" },
  { value: "prefix", label: "Words in front, if filled" },
];
export const PRICES: Option<string>[] = ["$1,234.50", "£1,234.50", "€1.234,50", "1.234,50 €", "1 234,50 kr", "₹1,234.50", "1,234.50"].map(
  (v) => ({ value: v, label: v }),
);
export const DATES: Option<string>[] = [
  ["d MMM yyyy", "24 Dec 2026"],
  ["dd/MM/yyyy", "24/12/2026"],
  ["MM/dd/yyyy", "12/24/2026"],
  ["dd.MM.yyyy", "24.12.2026"],
  ["yyyy-MM-dd", "2026-12-24"],
  ["MMM yyyy", "Dec 2026"],
  ["EEE d MMM", "Thu 24 Dec"],
  ["yyMMdd", "261224, for GS1 codes"],
].map(([value, label]) => ({ value: value as string, label: label as string }));
const UNITS: Option<"d" | "w" | "m" | "y">[] = [
  { value: "d", label: "days" },
  { value: "w", label: "weeks" },
  { value: "m", label: "months" },
  { value: "y", label: "years" },
];

/** Put text where the cursor is, and leave the cursor behind it. */
export function insertInto(a: HTMLTextAreaElement | HTMLInputElement | null, text: string, t: string, set: (v: string) => void) {
  const [i, j] = [a?.selectionStart ?? text.length, a?.selectionEnd ?? text.length];
  set(text.slice(0, i) + t + text.slice(j));
  setTimeout(() => {
    a?.focus();
    a?.setSelectionRange(i + t.length, i + t.length);
  }, 60);
}

export function FieldButton({ onPick }: { onPick: (text: string) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <P.Root open={open} onOpenChange={setOpen}>
      <P.Trigger render={<Button tone="quiet" icon={IconBraces} className="h-7 px-1.5" />}>Insert field</P.Trigger>
      <P.Portal>
        <P.Positioner sideOffset={4} align="start" className="z-50" collisionPadding={8}>
          <P.Popup className="pop flex max-h-[min(460px,var(--available-height))] w-72 flex-col rounded-lg border border-line-2 bg-card shadow-float outline-none">
            <FieldList
              onPick={(t) => {
                setOpen(false);
                onPick(t);
              }}
            />
          </P.Popup>
        </P.Positioner>
      </P.Portal>
    </P.Root>
  );
}

function FieldList({ onPick }: { onPick: (text: string) => void }) {
  const [as, setAs] = useState<As>("plain");
  const [price, setPrice] = useState("$1,234.50");
  const [date, setDate] = useState("d MMM yyyy");
  const [wait, setWait] = useState({ n: 6, unit: "m" as "d" | "w" | "m" | "y" });
  const [digits, setDigits] = useState(4);
  const [words, setWords] = useState("Size ");
  const { columns, ids, at, design } = useEditor();
  const id = ids[at];
  const row = useQuery({ queryKey: ["row", id], queryFn: () => ipc.someLines([id as number]), enabled: id !== undefined, staleTime: 0 });
  const counters = useCounters().data ?? [];
  const tail = () => {
    if (as === "plain") return "";
    if (as === "price") return `|price:${price}`;
    if (as === "date") return `|date:${date}`;
    if (as === "later") return `|add:${wait.n}${wait.unit}|date:${date}`;
    if (as === "pad" || as === "number") return `|${as}:${digits}`;
    if (as === "prefix") return `|prefix:${words.replace(/[{}|]/g, "")}`;
    return `|${as}`;
  };
  const pick = (source: string) => {
    const dated = source === "#date" && as === "plain" ? `|date:${date}` : "";
    onPick(`{${source}${dated}${tail()}}`);
  };
  const row_ = (source: string, name: string, value?: string) => (
    <button
      key={source}
      type="button"
      onClick={() => pick(source)}
      className="flex h-7 w-full items-center justify-between gap-3 rounded px-2 text-left hover:bg-hover focus-visible:bg-hover active:bg-press"
    >
      <span className="shrink-0 truncate">{name}</span>
      {value && <span className="truncate text-sm text-ink-2">{value}</span>}
    </button>
  );
  const head = (t: string) => <div className="press px-2 pt-2 pb-0.5 text-sm text-ink-2">{t}</div>;
  return (
    <>
      <div className="flex flex-col gap-2 border-b border-line p-3">
        <Choice label="Show it as" value={as} options={FORMATS} onValue={setAs} />
        {as === "price" && <Choice label="Price style" value={price} options={PRICES} onValue={setPrice} />}
        {as === "later" && (
          <div className="grid grid-cols-2 gap-2">
            <NumberField
              label="Later by"
              value={wait.n}
              min={1}
              max={3650}
              places={0}
              onValue={(n) => setWait({ ...wait, n: Math.round(n) })}
            />
            <Choice label="Unit" value={wait.unit} options={UNITS} onValue={(unit) => setWait({ ...wait, unit })} />
          </div>
        )}
        {(as === "date" || as === "later") && <Choice label="Date style" value={date} options={DATES} onValue={setDate} />}
        {(as === "pad" || as === "number") && (
          <NumberField
            label={as === "pad" ? "Digits in all" : "Decimals"}
            value={digits}
            min={0}
            max={20}
            places={0}
            onValue={(n) => setDigits(Math.round(n))}
          />
        )}
        {as === "prefix" && <TextField label="Words in front" value={words} onValue={setWords} />}
      </div>
      <div className="min-h-0 flex-1 overflow-auto p-1">
        {columns.length > 0 && head("Columns")}
        {columns.map((c, i) => row_(c, c, row.data?.[0]?.cells[i]))}
        {!design?.table && <p className="px-2 py-2 text-sm text-ink-2">Choose a table for this label to use its columns here.</p>}
        {head("Date and place in the job")}
        {row_("#date", "Today")}
        {row_("#time", "Time of printing")}
        {row_("#record", "Record number")}
        {row_("#copy", "Copy number")}
        {row_("#copies", "Copies in all")}
        {head("Counters")}
        {counters.map((c) => row_(`#counter:${c.name}`, c.name, String(Math.abs(c.next)).padStart(c.width, "0")))}
        <button
          type="button"
          onClick={() => openDialog({ kind: "counters" })}
          className="flex h-7 w-full items-center gap-1.5 rounded px-2 hover:bg-hover"
        >
          <IconPlus size={15} /> New counter
        </button>
      </div>
    </>
  );
}
