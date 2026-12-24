// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { create } from "zustand";
import { type AppError, type Boot, ipc, isAppError, type Printer, type Progress, type Stock } from "@/lib/ipc";
import { jobNumber } from "@/lib/job";
import type { Units } from "@/lib/units";

export type Screen = "labels" | "design" | "records" | "check" | "print" | "history";
export type DialogState =
  | { kind: "settings"; at?: "look" | "sizes" | "data" | "about" }
  | { kind: "size"; stock: Stock | null; name?: string; done: (s: Stock, name: string) => void }
  | { kind: "import"; path: string }
  | { kind: "paste" }
  | { kind: "newTable" }
  | { kind: "columns"; table: string }
  | { kind: "counters" }
  | { kind: "printer"; printer: Printer }
  | { kind: "symbols"; done: (id: string) => void }
  | { kind: "pictures"; done: (id: string, w: number, h: number) => void }
  | { kind: "keys" }
  | { kind: "code"; text: string; talk: string }
  | { kind: "ask"; title: string; text: string; yes: string; no?: string; danger?: boolean; run: () => void; otherwise?: () => void }
  | { kind: "name"; title: string; label: string; value: string; yes: string; run: (v: string) => void };

export interface Message {
  id: number;
  tone: "ok" | "error" | "info";
  title: string;
  body?: string;
  action?: { label: string; run: () => void };
}
export interface JobState {
  id: number;
  title: string;
  progress: Progress | null;
  stopping: boolean;
}
interface AppState {
  screen: Screen;
  boot: Boot | null;
  settings: Record<string, string>;
  dialog: DialogState | null;
  palette: boolean;
  message: Message | null;
  job: JobState | null;
  /** What the print screen should start with. */
  toPrint: { design?: string; ids?: number[] } | null;
}
export const useApp = create<AppState>(() => ({
  screen: "labels",
  boot: null,
  settings: {},
  dialog: null,
  palette: false,
  message: null,
  job: null,
  toPrint: null,
}));
const put = useApp.setState;

export const go = (screen: Screen) => put({ screen });
export const openDialog = (dialog: DialogState) => put({ dialog, palette: false });
export const closeDialog = () => put({ dialog: null });

export function setting(key: string, value: string) {
  put((s) => ({ settings: { ...s.settings, [key]: value } }));
  ipc.set(key, value).catch(fail);
}
export const useUnits = () => useApp((s) => (s.settings.units === "in" ? "in" : "mm")) as Units;
export const units = (): Units => (useApp.getState().settings.units === "in" ? "in" : "mm");

let last = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
/** One message at a time, on its own line. Good news leaves by itself. */
export function say(m: Omit<Message, "id">) {
  const id = ++last;
  clearTimeout(timer);
  put({ message: { ...m, id } });
  if (m.tone !== "error") timer = setTimeout(() => hush(id), m.action ? 9000 : 5000);
}
export const hush = (id?: number) => put((s) => (id === undefined || s.message?.id === id ? { message: null } : s));

export function fail(e: unknown) {
  const err: AppError = isAppError(e)
    ? e
    : { code: "internal", message: "Something went wrong inside Tagpress.", hint: "Your designs are safe. Try again." };
  if (!isAppError(e)) console.error(e);
  say({ tone: err.code === "cancelled" ? "info" : "error", title: err.message, body: err.hint });
}

/** One long piece of work at a time, with progress and a way to stop it. */
export async function runJob<T>(title: string, f: (id: number, tick: (p: Progress) => void) => Promise<T>): Promise<T | null> {
  if (useApp.getState().job) {
    say({ tone: "info", title: "One job at a time.", body: "Wait for the current one, or stop it." });
    return null;
  }
  const id = jobNumber();
  put({ job: { id, title, progress: null, stopping: false }, message: null });
  try {
    return await f(id, (progress) => put((s) => (s.job?.id === id ? { job: { ...s.job, progress } } : s)));
  } catch (e) {
    fail(e);
    return null;
  } finally {
    put({ job: null });
  }
}
export function stopJob() {
  const j = useApp.getState().job;
  if (!j) return;
  put({ job: { ...j, stopping: true } });
  ipc.stop(j.id).catch(fail);
}
