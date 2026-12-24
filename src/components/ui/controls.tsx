// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Checkbox as C } from "@base-ui/react/checkbox";
import { Popover as P } from "@base-ui/react/popover";
import { Select as S } from "@base-ui/react/select";
import { Slider as Sl } from "@base-ui/react/slider";
import { Switch as Sw } from "@base-ui/react/switch";
import { Tooltip } from "@base-ui/react/tooltip";
import { IconCheck, IconChevronDown, IconLoader2, IconMinus, type TablerIcon } from "@tabler/icons-react";
import clsx from "clsx";
import { type ComponentProps, type ReactElement, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { useUnits } from "@/app/store";
import { parseLength, parseNumber, show } from "@/lib/units";

export type Icon = TablerIcon;
type El = ReactElement<Record<string, unknown>>;
type Where = "top" | "bottom" | "left" | "right";

export function Tip({ label, keys, side = "bottom", children }: { label: string; keys?: string; side?: Where; children: ReactElement }) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger render={children as El} />
      <Tooltip.Portal>
        <Tooltip.Positioner side={side} sideOffset={6} className="z-60">
          <Tooltip.Popup className="pop flex max-w-64 items-center gap-2 rounded bg-bar px-2 py-1 text-sm text-on-bar shadow-float ring-1 ring-on-bar/15">
            {label}
            {keys && <span className="num text-on-bar-2">{keys}</span>}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

type Tone = "plain" | "main" | "quiet" | "danger";
const tones: Record<Tone, string> = {
  plain: "bg-field border border-line-2 hover:bg-hover active:bg-press",
  main: "bg-tape text-on-tape font-semibold border border-on-tape/70 hover:bg-tape-2 active:brightness-95",
  quiet: "border border-transparent hover:bg-hover active:bg-press",
  danger: "bg-field border border-stop text-stop hover:bg-stop-bg active:brightness-95",
};
export function Button({
  tone = "plain",
  busy,
  icon: I,
  big,
  className,
  children,
  ...p
}: ComponentProps<"button"> & { tone?: Tone; busy?: boolean; icon?: Icon; big?: boolean }) {
  return (
    <button
      type="button"
      {...p}
      data-main={tone === "main" || undefined}
      aria-busy={busy || undefined}
      disabled={p.disabled || busy}
      className={clsx(
        "inline-flex shrink-0 items-center justify-center gap-1.5 rounded font-medium whitespace-nowrap transition-colors duration-100 disabled:opacity-45",
        big ? "press h-10 px-5 text-[17px]/6" : "h-[30px] px-3",
        tones[tone],
        className,
      )}
    >
      {busy ? <IconLoader2 size={16} className="animate-spin" /> : I && <I size={big ? 19 : 16} stroke={1.75} />}
      {children}
    </button>
  );
}

export function IconButton({
  icon: I,
  label,
  keys,
  on,
  side,
  size = 30,
  glyph = 18,
  className,
  ...p
}: Omit<ComponentProps<"button">, "children"> & {
  icon: Icon;
  label: string;
  keys?: string;
  on?: boolean;
  side?: Where;
  size?: number;
  glyph?: number;
}) {
  return (
    <Tip label={label} keys={keys} side={side}>
      <button
        type="button"
        aria-label={label}
        aria-pressed={on}
        {...p}
        style={{ width: size, height: size, ...p.style }}
        className={clsx(
          "grid shrink-0 place-items-center rounded transition-colors duration-100 disabled:opacity-35",
          on ? "bg-press hover:bg-line" : "hover:bg-hover active:bg-press disabled:hover:bg-transparent",
          className,
        )}
      >
        <I size={glyph} stroke={1.75} />
      </button>
    </Tip>
  );
}

export const fieldClass =
  "h-[30px] w-full min-w-0 rounded border border-line-2 bg-field px-2 hover:border-ink-2 focus:border-ink focus:outline-1 focus:outline-ink disabled:opacity-50";
export const labelClass = "text-sm text-ink-2";

export function Labeled({
  label,
  hint,
  error,
  children,
  className,
}: {
  label: string;
  hint?: ReactNode;
  error?: string;
  children: (id: string) => ReactNode;
  className?: string;
}) {
  const id = useId();
  return (
    <div className={clsx("flex min-w-0 flex-col gap-1", className)}>
      <label htmlFor={id} className={labelClass}>
        {label}
      </label>
      {children(id)}
      {error ? <p className="text-sm text-stop">{error}</p> : hint && <p className={labelClass}>{hint}</p>}
    </div>
  );
}
export function TextField({
  label,
  hint,
  error,
  value,
  onValue,
  className,
  bare,
  ...p
}: Omit<ComponentProps<"input">, "value"> & {
  label: string;
  hint?: ReactNode;
  error?: string;
  value: string;
  onValue: (v: string) => void;
  bare?: boolean;
}) {
  const input = (id?: string) => (
    <input
      id={id}
      aria-label={bare ? label : undefined}
      spellCheck={false}
      autoComplete="off"
      aria-invalid={!!error}
      {...p}
      value={value}
      onChange={(e) => onValue(e.target.value)}
      className={clsx(fieldClass, className)}
    />
  );
  return bare ? (
    input()
  ) : (
    <Labeled label={label} hint={hint} error={error}>
      {input}
    </Labeled>
  );
}

/** A number typed freely: sums and fractions work, arrows step, and nothing jumps while typing. */
export function NumberField({
  label,
  value,
  onValue,
  min = Number.NEGATIVE_INFINITY,
  max = Number.POSITIVE_INFINITY,
  step = 1,
  unit,
  places = 2,
  read = parseNumber,
  write,
  inline,
  bare,
  mixed,
  disabled,
  className,
}: {
  label: string;
  value: number;
  onValue: (n: number) => void;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  places?: number;
  read?: (s: string) => number | null;
  write?: (n: number) => string;
  /** Short name inside the box. */
  inline?: string;
  bare?: boolean;
  mixed?: boolean;
  disabled?: boolean;
  className?: string;
}) {
  const text = write ? write(value) : String(Number(value.toFixed(places)));
  const [draft, setDraft] = useState<string | null>(null);
  const skip = useRef(false);
  const clamp = (n: number) => Math.min(max, Math.max(min, n));
  const commit = () => {
    if (draft !== null && !skip.current) {
      const n = read(draft);
      if (n !== null && draft !== text) onValue(clamp(n));
    }
    skip.current = false;
    setDraft(null);
  };
  const box = (id?: string) => (
    <div className={clsx("relative flex items-center", disabled && "opacity-50")}>
      {inline && <span className="press pointer-events-none absolute left-2 text-sm text-ink-2">{inline}</span>}
      <input
        id={id}
        aria-label={id ? undefined : label}
        inputMode="decimal"
        autoComplete="off"
        disabled={disabled}
        placeholder={mixed ? "mixed" : undefined}
        value={draft ?? (mixed ? "" : text)}
        onChange={(e) => setDraft(e.target.value)}
        onFocus={(e) => e.target.select()}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            commit();
            e.currentTarget.select();
          } else if (e.key === "Escape" && draft !== null) {
            skip.current = true;
            setDraft(null);
            e.stopPropagation();
          } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
            e.preventDefault();
            const from = (draft !== null ? read(draft) : null) ?? value;
            const k = (e.key === "ArrowUp" ? 1 : -1) * step * (e.shiftKey ? 10 : 1);
            setDraft(null);
            onValue(clamp(Math.round((from + k) * 1000) / 1000));
          }
        }}
        className={clsx(fieldClass, "num", inline && "pl-7", unit && "pr-8", className)}
      />
      {unit && <span className="pointer-events-none absolute right-2 text-sm text-ink-2">{unit}</span>}
    </div>
  );
  return inline || bare ? box() : <Labeled label={label}>{box}</Labeled>;
}
/** A length kept in millimetres, typed in the chosen unit. */
export function LengthField(p: Omit<ComponentProps<typeof NumberField>, "read" | "write" | "unit">) {
  const u = useUnits();
  return (
    <NumberField {...p} unit={u} read={(s) => parseLength(s, u)} write={(n) => show(n, u)} step={u === "mm" ? (p.step ?? 0.5) : 0.635} />
  );
}
export function Stepper({
  label,
  value,
  onValue,
  min = 1,
  max = 100000,
  big,
}: {
  label: string;
  value: number;
  onValue: (n: number) => void;
  min?: number;
  max?: number;
  big?: boolean;
}) {
  const side = clsx(
    "grid shrink-0 place-items-center border border-line-2 bg-field hover:bg-hover active:bg-press disabled:opacity-45",
    big ? "size-12 text-2xl" : "size-[30px] text-lg",
  );
  return (
    <div role="group" aria-label={label} className="flex">
      <button
        type="button"
        aria-label="One less"
        disabled={value <= min}
        onClick={() => onValue(Math.max(min, value - 1))}
        className={clsx(side, "rounded-l border-r-0")}
      >
        −
      </button>
      <NumberField
        bare
        label={label}
        value={value}
        min={min}
        max={max}
        places={0}
        onValue={(n) => onValue(Math.round(n))}
        className={clsx("rounded-none text-center", big ? "press h-12 w-28 text-2xl" : "w-16")}
      />
      <button
        type="button"
        aria-label="One more"
        disabled={value >= max}
        onClick={() => onValue(Math.min(max, value + 1))}
        className={clsx(side, "rounded-r border-l-0")}
      >
        +
      </button>
    </div>
  );
}

export const popupClass =
  "pop max-h-80 min-w-[var(--anchor-width)] overflow-auto rounded-lg border border-line-2 bg-card p-1 shadow-float outline-none";
export const rowClass = "flex min-h-7 items-center gap-2 rounded px-2 outline-none data-highlighted:bg-hover data-disabled:opacity-45";

export interface Option<T extends string> {
  value: T;
  label: string;
  note?: string;
  group?: string;
}
export function Choice<T extends string>({
  label,
  value,
  options,
  onValue,
  bare,
  placeholder,
  disabled,
  className,
}: {
  label: string;
  value: T | null;
  options: Option<T>[];
  onValue: (v: T) => void;
  bare?: boolean;
  placeholder?: string;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <S.Root items={options} value={value} disabled={disabled} onValueChange={(v) => v !== null && onValue(v as T)}>
      <div className={clsx("flex min-w-0 flex-col gap-1", className)}>
        <S.Label className={bare ? "sr-only" : labelClass}>{label}</S.Label>
        <S.Trigger className={clsx(fieldClass, "flex items-center justify-between gap-2 text-left data-disabled:opacity-50")}>
          <S.Value className="truncate" placeholder={placeholder ?? "Choose"} />
          <S.Icon>
            <IconChevronDown size={15} />
          </S.Icon>
        </S.Trigger>
      </div>
      <S.Portal>
        <S.Positioner sideOffset={3} className="z-50" alignItemWithTrigger={false}>
          <S.Popup className={popupClass}>
            {options.map((o, i) => (
              <div key={o.value}>
                {o.group && o.group !== options[i - 1]?.group && <div className="press px-2 pt-2 pb-1 text-sm text-ink-2">{o.group}</div>}
                <S.Item value={o.value} className={clsx(rowClass, "pr-4")}>
                  <span className="w-4 shrink-0">
                    <S.ItemIndicator>
                      <IconCheck size={15} />
                    </S.ItemIndicator>
                  </span>
                  <S.ItemText className="flex-1 whitespace-nowrap">{o.label}</S.ItemText>
                  {o.note && <span className="num text-sm text-ink-2">{o.note}</span>}
                </S.Item>
              </div>
            ))}
          </S.Popup>
        </S.Positioner>
      </S.Portal>
    </S.Root>
  );
}
export function Range({
  label,
  value,
  min,
  max,
  step = 1,
  show: text,
  onValue,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  show?: (n: number) => string;
  onValue: (n: number) => void;
}) {
  return (
    <Sl.Root
      value={value}
      min={min}
      max={max}
      step={step}
      onValueChange={(v) => onValue(typeof v === "number" ? v : (v[0] ?? min))}
      className="flex flex-col gap-1"
    >
      <div className="flex justify-between text-sm text-ink-2">
        <Sl.Label>{label}</Sl.Label>
        <span className="num">{text ? text(value) : value}</span>
      </div>
      <Sl.Control className="flex h-5 items-center">
        <Sl.Track className="h-1 w-full bg-line-2/60">
          <Sl.Indicator className="bg-ink" />
          <Sl.Thumb className="h-4 w-2.5 rounded-sm border border-on-tape/70 bg-tape has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-ink" />
        </Sl.Track>
      </Sl.Control>
    </Sl.Root>
  );
}
export function Toggle({
  label,
  hint,
  value,
  onValue,
  disabled,
}: {
  label: string;
  hint?: string;
  value: boolean;
  onValue: (v: boolean) => void;
  disabled?: boolean;
}) {
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: Switch.Root renders the input
    <label className="flex items-start justify-between gap-3 py-0.5">
      <span>
        {label}
        {hint && <span className="block text-sm text-ink-2">{hint}</span>}
      </span>
      <Sw.Root
        checked={value}
        onCheckedChange={onValue}
        disabled={disabled}
        className="mt-px flex h-[18px] w-8 shrink-0 items-center rounded border border-line-2 bg-field p-0.5 transition-colors duration-120 data-checked:border-on-tape/70 data-checked:bg-tape data-disabled:opacity-50"
      >
        <Sw.Thumb className="h-full w-3 rounded-sm bg-ink-2 transition-transform duration-120 data-checked:translate-x-3.5 data-checked:bg-on-tape" />
      </Sw.Root>
    </label>
  );
}
export function Check({ label, value, some, onValue }: { label: string; value: boolean; some?: boolean; onValue: (v: boolean) => void }) {
  return (
    <C.Root
      aria-label={label}
      checked={value}
      indeterminate={some && !value}
      onCheckedChange={onValue}
      className="grid size-4 shrink-0 place-items-center rounded-sm border border-line-2 bg-field data-checked:border-on-tape data-checked:bg-tape data-checked:text-on-tape data-indeterminate:border-on-tape data-indeterminate:bg-tape data-indeterminate:text-on-tape"
    >
      <C.Indicator>{some && !value ? <IconMinus size={12} stroke={3} /> : <IconCheck size={12} stroke={3} />}</C.Indicator>
    </C.Root>
  );
}
export function Segments<T extends string>({
  label,
  value,
  options,
  onValue,
}: {
  label: string;
  value: T | null;
  options: { value: T; label: string; icon?: Icon }[];
  onValue: (v: T) => void;
}) {
  return (
    <div role="group" aria-label={label} className="flex h-[30px] shrink-0 rounded border border-line-2 bg-field">
      {options.map((o) => {
        const b = (
          <button
            key={o.value}
            type="button"
            aria-pressed={o.value === value}
            aria-label={o.icon ? o.label : undefined}
            onClick={() => onValue(o.value)}
            className={clsx(
              "grid min-w-0 grow place-items-center border-line-2 px-2.5 whitespace-nowrap transition-colors duration-100 first:rounded-l-[2px] last:rounded-r-[2px] not-last:border-r",
              o.value === value ? "bg-tape text-on-tape" : "hover:bg-hover active:bg-press",
            )}
          >
            {o.icon ? <o.icon size={17} stroke={1.75} /> : o.label}
          </button>
        );
        return o.icon ? (
          <Tip key={o.value} label={o.label}>
            {b}
          </Tip>
        ) : (
          b
        );
      })}
    </div>
  );
}
export const Kbd = ({ children }: { children: ReactNode }) => (
  <kbd className="num rounded-sm border border-line-2 bg-field px-1.5 py-px font-sans text-xs text-ink-2">{children}</kbd>
);

const INKS = ["#16130f", "#5b5148", "#ffffff", "#f3e6cd", "#a8210f", "#d9571e", "#e0a100", "#2c6237", "#1f4e79", "#5a2a5e"];
/** Printing inks, plus any colour by number. */
export function ColorField({
  label,
  value,
  onValue,
  none,
  bare,
}: {
  label: string;
  value: string | null;
  onValue: (c: string | null) => void;
  none?: string;
  bare?: boolean;
}) {
  const [draft, setDraft] = useState(value ?? "");
  useEffect(() => setDraft(value ?? ""), [value]);
  const chip = (c: string | null) => (
    <span
      className="size-4 shrink-0 rounded-sm border border-line-2"
      style={{ background: c ?? "linear-gradient(to top right, transparent 46%, var(--stop) 46% 54%, transparent 54%)" }}
    />
  );
  return (
    <div className="flex min-w-0 flex-col gap-1">
      {!bare && <span className={labelClass}>{label}</span>}
      <P.Root>
        <P.Trigger aria-label={`${label}: ${value ?? none ?? "none"}`} className={clsx(fieldClass, "flex items-center gap-2 text-left")}>
          {chip(value)}
          <span className="num truncate">{value ?? none}</span>
        </P.Trigger>
        <P.Portal>
          <P.Positioner sideOffset={4} className="z-50">
            <P.Popup className="pop w-52 rounded-lg border border-line-2 bg-card p-3 shadow-float outline-none">
              <div className="grid grid-cols-5 gap-1.5">
                {INKS.map((c) => (
                  <button
                    key={c}
                    type="button"
                    aria-label={c}
                    aria-pressed={c === value}
                    onClick={() => onValue(c)}
                    className="grid h-8 place-items-center rounded border border-line-2 aria-pressed:outline-2 aria-pressed:outline-offset-1 aria-pressed:outline-ink"
                    style={{ background: c }}
                  />
                ))}
              </div>
              <div className="mt-3 flex gap-1.5">
                <input
                  aria-label="Colour number"
                  value={draft}
                  placeholder="#1b1610"
                  spellCheck={false}
                  onChange={(e) => {
                    setDraft(e.target.value);
                    const m = /^#?([0-9a-f]{6}|[0-9a-f]{3})$/i.exec(e.target.value.trim());
                    if (m) onValue(`#${m[1]?.toLowerCase()}`);
                  }}
                  className={clsx(fieldClass, "num")}
                />
                <Tip label="Any colour">
                  <input
                    type="color"
                    aria-label="Any colour"
                    value={value?.length === 7 ? value : "#000000"}
                    onChange={(e) => onValue(e.target.value)}
                    className="h-[30px] w-9 shrink-0 rounded border border-line-2 bg-field p-0.5"
                  />
                </Tip>
              </div>
              {none && (
                <Button tone="quiet" className="mt-2 w-full" onClick={() => onValue(null)}>
                  {none}
                </Button>
              )}
            </P.Popup>
          </P.Positioner>
        </P.Portal>
      </P.Root>
    </div>
  );
}
