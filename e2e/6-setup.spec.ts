// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { readFileSync } from "node:fs";
import { expect, message, out, test } from "./app";

test("a size of one's own is kept and used", async ({ tp }) => {
  const { page, run } = tp;
  await run("newLabel");
  await page.getByRole("textbox", { name: "Find a size" }).fill("nothing like it");
  await page.getByRole("button", { name: "Make your own" }).click();
  const d = page.getByRole("dialog", { name: "Own label size" });
  await d.getByLabel("Name", { exact: true }).fill("Honey lid");
  await d.getByLabel("Width", { exact: true }).fill("43.5");
  await d.getByLabel("Height", { exact: true }).fill("0.9 in");
  await d.getByLabel("Name", { exact: true }).click();
  await d.getByRole("button", { name: "Save this size" }).click();
  await page.getByRole("button", { name: "Make the label" }).click();
  await expect(page.locator("[data-canvas]")).toBeVisible();
  await expect(page.getByLabel("Settings of what is selected")).toContainText("43.5 × 22.9 mm");
});

test("measuring a test print corrects the printer, and the ZPL moves with it", async ({ tp }) => {
  test.setTimeout(120_000);
  const { page, run, answer, starter } = tp;
  await starter("small-price");
  const zpl = async (name: string) => {
    await run("go", "print");
    await expect(page.locator("[data-total]")).toHaveText("6 labels", { timeout: 20000 });
    await answer(out(name));
    await page.getByLabel("Checks and printing").getByRole("button", { name: "Print", exact: true }).click();
    await expect(message(page)).toContainText("6 labels", { timeout: 30000 });
    await message(page).getByRole("button", { name: "Close this message" }).click();
    return readFileSync(out(name), "latin1");
  };
  const id = await page.evaluate(async () => {
    const tp = (
      window as unknown as {
        __tp: {
          newPrinter: () => object;
          ipc: { savePrinter: (p: object) => Promise<{ id: string }> };
          setting: (k: string, v: string) => void;
        };
      }
    ).__tp;
    const p = await tp.ipc.savePrinter({ ...tp.newPrinter(), name: "Ruler test", via: { type: "file" } });
    tp.setting("printer", p.id);
    return p.id;
  });
  await page.evaluate(() => (window as unknown as { __tp: { again: (k: string) => void } }).__tp.again("printers"));
  await page.waitForTimeout(500);
  const before = await zpl("ruler-1.zpl");
  await page.getByRole("button", { name: "Printer settings and lining up" }).click();
  const d = page.getByRole("dialog");
  await d.getByLabel("Move right").fill("2");
  await d.getByLabel("Move down").fill("1");
  await d.getByRole("button", { name: "Save printer" }).click();
  await expect(d).toHaveCount(0);
  const after = await zpl("ruler-2.zpl");
  expect(id).toBeTruthy();
  // 2 mm and 1 mm are 16 and 8 dots at 203 dpi.
  const at = (z: string) => (z.match(/\^FO(\d+),(\d+)/) ?? []).slice(1).map(Number);
  const [[x0 = 0, y0 = 0], [x1 = 0, y1 = 0]] = [at(before), at(after)];
  expect([x1 - x0, y1 - y0]).toEqual([16, 8]);
});

test("a backup brings back what was lost, and changes nothing else", async ({ tp }) => {
  const { page, run, answer } = tp;
  await run("openDialog", { kind: "newTable" });
  const d = page.getByRole("dialog");
  await d.getByLabel("Name", { exact: true }).fill("Honey");
  await d.getByRole("button", { name: "Make the table" }).click();
  await run("go", "records");
  await expect(page.getByRole("button", { name: /^Honey/ })).toBeVisible();
  const file = out("backup.json");
  await answer(file);
  await run("openDialog", { kind: "settings" });
  await page.getByRole("button", { name: "Your data" }).click();
  await page.getByRole("button", { name: "Save a backup" }).click();
  await expect(message(page)).toContainText(/backup/i);
  expect(readFileSync(file, "utf8")).toContain("Honey");
  // Losing a table and bringing it back.
  const before = await page.evaluate(async () => {
    const tp = (
      window as unknown as {
        __tp: { ipc: { tables: () => Promise<{ id: string; name: string }[]>; deleteTable: (id: string) => Promise<void> } };
      }
    ).__tp;
    const all = await tp.ipc.tables();
    await tp.ipc.deleteTable(all.find((t) => t.name === "Honey")?.id ?? "");
    return all.length;
  });
  await answer(file);
  await page.getByRole("button", { name: "Bring back a backup" }).click();
  await expect
    .poll(
      () =>
        page.evaluate(
          async () => (await (window as unknown as { __tp: { ipc: { tables: () => Promise<unknown[]> } } }).__tp.ipc.tables()).length,
        ),
      { timeout: 10000 },
    )
    .toBe(before);
  await page.keyboard.press("Escape");
  await run("go", "records");
  await page.getByRole("button", { name: /^Honey/ }).click();
  await expect(page.getByRole("columnheader", { name: "Price" })).toBeVisible();
});

test("About names the maker, and the website opens only when clicked", async ({ tp }) => {
  const { page, run } = tp;
  await run("openDialog", { kind: "settings", at: "about" });
  const about = page.getByRole("dialog");
  await expect(about).toContainText("Made by Waseem Anjum");
  await expect(about).toContainText("Copyright © 2026 Waseem Anjum");
  // The call is caught here, so that no browser opens on the tester's screen.
  await page.evaluate(() => {
    const w = window as unknown as { __tp: { ipc: { openWebsite: () => Promise<void> } }; __asked: number };
    w.__asked = 0;
    w.__tp.ipc.openWebsite = async () => {
      w.__asked++;
    };
  });
  const asked = () => page.evaluate(() => (window as unknown as { __asked: number }).__asked);
  expect(await asked()).toBe(0);
  await about.getByRole("button", { name: "fabwaseem.com" }).click();
  expect(await asked()).toBe(1);
  await page.reload();
});
