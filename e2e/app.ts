// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { test as base, type CDPSession, chromium, expect, type Page } from "@playwright/test";

export const OUT = resolve(".fixtures/e2e");
mkdirSync(OUT, { recursive: true });
export const out = (n: string) => resolve(OUT, n);

async function find(quick: boolean) {
  const browser = await chromium.connectOverCDP("http://127.0.0.1:9349");
  for (let i = 0; i < 40; i++) {
    const page = browser
      .contexts()
      .flatMap((c) => c.pages())
      .find((p) => /localhost:1449|tauri/.test(p.url()) && p.url().includes("quick") === quick);
    if (page) return { browser, page };
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("Tagpress is not running with its test port open.");
}

export interface Tp {
  page: Page;
  cdp: CDPSession;
  /** Call something the page itself exports, for things a system dialog or a long setup would need. */
  run: (f: string, ...a: unknown[]) => Promise<void>;
  /** The next file picker answers with this. */
  answer: (v: unknown) => Promise<void>;
  /** A page error, a console error or a missing file, whatever caused it. */
  errors: string[];
  size: (w: number, h: number, scale?: number) => Promise<void>;
  starter: (id: string) => Promise<void>;
}
export const test = base.extend<{ tp: Tp }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright wants the pattern
  tp: async ({}, use) => {
    const { browser, page } = await find(false);
    const cdp = await page.context().newCDPSession(page);
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    page.on("response", (r) => r.status() >= 400 && errors.push(`${r.status()} ${r.url()}`));
    page.setDefaultTimeout(8000);
    const size = async (width: number, height: number, deviceScaleFactor = 1) => {
      await cdp.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor, mobile: false });
    };
    await size(1440, 900);
    await page.reload({ timeout: 30000 });
    await page.waitForFunction(() => "__tp" in window, null, { timeout: 25000 });
    const run = (f: string, ...a: unknown[]) =>
      page.evaluate(
        async ([f, a]) => {
          await (window as unknown as { __tp: Record<string, (...a: unknown[]) => unknown> }).__tp[f as string]?.(...(a as unknown[]));
        },
        [f, a] as const,
      );
    await use({
      page,
      cdp,
      errors,
      size,
      run,
      answer: (v) =>
        page.evaluate((v) => {
          const w = window as unknown as { __answers?: unknown[] };
          w.__answers = [...(w.__answers ?? []), v];
        }, v),
      starter: async (id) => {
        await run("takeStarter", id);
        await expect(page.locator("[data-canvas]")).toBeVisible();
      },
    });
    expect(errors, "nothing went wrong in the background").toEqual([]);
    await browser.close();
  },
});
export { expect };

export async function quick() {
  const { browser, page } = await find(true);
  page.setDefaultTimeout(8000);
  return { browser, page };
}
/** What an independent PDF reader finds: page sizes in mm and the barcodes an independent decoder reads. */
export function pdf(file: string): { pages: { w: number; h: number; codes: string[] }[] } {
  return JSON.parse(execFileSync("node", ["tools/read_pdf.mjs", file], { encoding: "utf8", maxBuffer: 1e8 }));
}
/** A cell of the table on screen, by column name and row number. */
export async function cell(page: Page, column: string, row: number) {
  const names = page.getByRole("columnheader");
  await expect(names.filter({ hasText: new RegExp(`^${column}$`) })).toBeVisible();
  // The tick box and the row number come first.
  const c = (await names.allTextContents()).indexOf(column) - 2;
  return page.locator(`#cell-${row - 1}-${c}`);
}
/** A new label on the first roll size on the shelf. */
export async function blank(tp: Tp, name?: string) {
  await tp.run("newLabel");
  const d = tp.page.getByRole("dialog");
  if (name) await d.getByRole("textbox", { name: "Name of the label" }).fill(name);
  await d.getByRole("textbox", { name: "Find a size" }).fill("4x6");
  await d.locator("[aria-pressed]").first().click();
  await d.locator("[data-main]").click();
  await expect(tp.page.locator("[data-canvas]")).toBeVisible();
}
export const message = (page: Page) => page.locator("[data-message]");
