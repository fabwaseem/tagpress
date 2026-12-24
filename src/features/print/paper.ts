// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { Printer } from "@/lib/ipc";

export type PaperKind = "roll" | "a4" | "letter";
export const PAPERS: Record<Exclude<PaperKind, "roll">, { size: [number, number] }> = {
  a4: { size: [210, 297] },
  letter: { size: [215.9, 279.4] },
};
/** Which paper each office printer holds, as last chosen. */
export function readPapers(s: string | undefined): Record<string, PaperKind> {
  try {
    return JSON.parse(s ?? "{}");
  } catch {
    return {};
  }
}
export const plainFor = (printer: Printer, saved: string | undefined): [number, number] | null => {
  const k = printer.talk === "windows" ? readPapers(saved)[printer.id] : undefined;
  return k && k !== "roll" ? PAPERS[k].size : null;
};
