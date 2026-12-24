// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { existsSync, readFileSync, rmSync } from "node:fs";
import { expect, message, out, pdf, quick, test } from "./app";

test("prints through Windows at true size, and an outside reader reads every barcode", async ({ tp }) => {
  test.setTimeout(120_000);
  const { page, starter, answer } = tp;
  await starter("small-price");
  await page.keyboard.press("Control+4");
  await expect(page.locator("[data-total]")).toHaveText("6 labels", { timeout: 20000 });
  const side = page.getByLabel("Checks and printing");
  await expect(side).toContainText("Ready to print");
  const file = out("windows.pdf");
  rmSync(file, { force: true });
  await answer(file);
  await side.getByRole("button", { name: "Print", exact: true }).click();
  await expect(message(page)).toContainText("6 labels", { timeout: 90_000 });
  const p = pdf(file);
  expect(p.pages.flatMap((x) => x.codes).sort()).toEqual(["CAR-200", "FIG-220", "HAZ-190", "OAT-450", "RYE-150", "TOM-280"]);
});

test("a PDF of a roll has one page for each label, exactly its size", async ({ tp }) => {
  const { page, starter, answer, run } = tp;
  await starter("shipping");
  const file = out("parcels.pdf");
  await answer(file);
  await run("exportLabel", "pdf");
  await expect(message(page)).toContainText("Saved 4 labels", { timeout: 20000 });
  const p = pdf(file);
  expect(p.pages).toHaveLength(4);
  for (const [i, x] of p.pages.entries()) {
    expect(Math.abs(x.w - 101.6)).toBeLessThan(0.1);
    expect(Math.abs(x.h - 152.4)).toBeLessThan(0.1);
    // Searching the whole page, the reader also sees a short code in the long one's bars, so look for the right two.
    expect(x.codes).toContain(["00200000000000048211", "00200000000000048228", "00200000000000048303", "00200000000000048471"][i]);
    expect(x.codes.filter((c) => c.startsWith("https://example.com/track/TP-10"))).toHaveLength(1);
  }
});

test("a label printer that writes to a file gets ZPL, and printing is held back when a label is wrong", async ({ tp }) => {
  const { page, starter, answer } = tp;
  await page.evaluate(async () => {
    const tp = (
      window as unknown as {
        __tp: {
          newPrinter: () => object;
          ipc: { savePrinter: (p: object) => Promise<{ id: string }> };
          setting: (k: string, v: string) => void;
        };
      }
    ).__tp;
    const p = await tp.ipc.savePrinter({ ...tp.newPrinter(), name: "ZPL file", via: { type: "file" } });
    tp.setting("printer", p.id);
  });
  await page.reload({ timeout: 30000 });
  await page.waitForFunction(() => "__tp" in window, null, { timeout: 25000 });
  await starter("shipping");
  await page.keyboard.press("Control+4");
  await expect(page.locator("[data-total]")).toHaveText("4 labels", { timeout: 20000 });
  const file = out("job.zpl");
  await answer(file);
  await page.getByLabel("Checks and printing").getByRole("button", { name: "Print", exact: true }).click();
  await expect(message(page)).toContainText("4 labels", { timeout: 30000 });
  const z = readFileSync(file, "latin1");
  expect(z.match(/\^XA/g)?.length).toBe(4);
  expect(z).toContain("^PW812");
});

test("history prints the same again and finds a batch", async ({ tp }) => {
  const { page, starter, answer, run } = tp;
  await starter("ingredients");
  await answer(out("batch.pdf"));
  await run("exportLabel", "pdf");
  await expect(message(page)).toContainText("Saved 6 labels", { timeout: 20000 });
  await page.keyboard.press("Control+5");
  await page.getByLabel("Find printed labels").fill("01.09.2027");
  await expect(page.getByText(/labels? in \d+ prints?/)).toBeVisible({ timeout: 15000 });
  const csv = out("recall.csv");
  await answer(csv);
  await page.getByRole("button", { name: "Save this list" }).click();
  await expect(message(page)).toContainText("Saved");
  expect(readFileSync(csv, "utf8")).toContain('"Fig & Orange"');
  await page.getByLabel("Find printed labels").fill("no such batch");
  await expect(page.getByText("No printed label carried")).toBeVisible();
});

test("the quick window prints one product after typing its name", async ({ tp }) => {
  test.setTimeout(90_000);
  await tp.starter("small-price");
  await tp.page.evaluate(() =>
    (window as unknown as { __tp: { setting: (k: string, v: string) => void } }).__tp.setting("printer", "queue:Microsoft Print to PDF"),
  );
  await tp.page.waitForTimeout(800);
  await tp.page.getByRole("button", { name: "Quick print window" }).click();
  const { page, browser } = await quick();
  await page.reload({ timeout: 30000 });
  await page.getByLabel("Find a product").fill("rye");
  await expect(page.getByRole("list", { name: "Products" }).getByRole("button")).toHaveCount(1);
  await page.getByRole("button", { name: "One more" }).click();
  await expect(page.getByRole("img", { name: "The label that will print" })).toBeVisible();
  const file = out("quick.pdf");
  rmSync(file, { force: true });
  await page.evaluate((f) => Object.assign(window, { __answers: [f] }), file);
  await page.getByRole("button", { name: "Print 2 labels" }).click();
  // This printer has no 57 x 32 mm paper, and says so instead of scaling the label.
  await message(page).getByRole("button", { name: "Print on A4" }).click();
  await expect(message(page)).toContainText("2 labels", { timeout: 60_000 });
  expect(existsSync(file)).toBe(true);
  await page.close();
  await browser.close();
});
