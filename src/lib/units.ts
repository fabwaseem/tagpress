// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

export type Units = "mm" | "in";
export const MM = 25.4;
const trim = (s: string) => (s.includes(".") ? s.replace(/\.?0+$/, "") : s);
/** Millimetres as people write them in their unit, without needless zeros. */
export const show = (mm: number, u: Units) =>
  trim(u === "mm" ? (Math.round(mm * 100) / 100).toFixed(2) : (mm / MM).toFixed(3)).replace(/^-0$/, "0");
export const size = (w: number, h: number, u: Units) =>
  u === "mm" ? `${trim(w.toFixed(1))} × ${trim(h.toFixed(1))} mm` : `${trim((w / MM).toFixed(2))} × ${trim((h / MM).toFixed(2))} in`;

/** Reads "12", "1/2 in", "2.5cm", "10+5". Plain numbers are in `u`; the answer is in millimetres. */
export function parseLength(text: string, u: Units): number | null {
  const t = text.trim().toLowerCase().replace(",", ".");
  const m = /^(.*?)\s*(mm|cm|in|inch|inches|"|pt)?$/.exec(t);
  const n = parseNumber(m?.[1] ?? "");
  if (n === null) return null;
  const k = { mm: 1, cm: 10, pt: MM / 72 }[m?.[2] ?? u] ?? MM;
  return n * k;
}
/** A number, a sum or a fraction. */
export function parseNumber(text: string): number | null {
  const t = text.trim().replace(",", ".");
  if (!/^[\d\s.+\-*/]+$/.test(t)) return null;
  const mixed = /^(\d+)\s+(\d+)\/(\d+)$/.exec(t);
  if (mixed) return Number(mixed[1]) + Number(mixed[2]) / Number(mixed[3]);
  if (/\d\s+[\d.]/.test(t)) return null;
  const parts = t.replace(/\s/g, "").match(/^-?\d*\.?\d+(?:[+\-*/]\d*\.?\d+)*$/);
  if (!parts) return null;
  const [first = "0", ...rest] = parts[0].match(/^-?\d*\.?\d+|[+\-*/]\d*\.?\d+/g) ?? [];
  // Times and divide bind first, as everywhere else.
  const sum: number[] = [Number(first)];
  for (const r of rest) {
    const n = Number(r.slice(1));
    const last = sum.length - 1;
    if (r[0] === "+") sum.push(n);
    else if (r[0] === "-") sum.push(-n);
    else sum[last] = r[0] === "*" ? (sum[last] ?? 0) * n : (sum[last] ?? 0) / n;
  }
  const v = sum.reduce((a, b) => a + b, 0);
  return Number.isFinite(v) ? v : null;
}

/** Where ruler ticks go: steps that stay readable at this zoom. */
export function ticks(pxPerMm: number, u: Units): { minor: number; major: number } {
  const unit = u === "mm" ? 1 : MM;
  const steps = u === "mm" ? [1, 5, 10, 50, 100] : [1 / 16, 1 / 8, 1 / 4, 1 / 2, 1, 2, 5];
  const minor = steps.find((s) => s * unit * pxPerMm >= 5) ?? 100;
  const major =
    (u === "mm" ? [5, 10, 20, 50, 100, 200] : [1 / 4, 1 / 2, 1, 2, 5, 10]).find((s) => s * unit * pxPerMm >= 44 && s > minor) ?? 200;
  return { minor: minor * unit, major: major * unit };
}
