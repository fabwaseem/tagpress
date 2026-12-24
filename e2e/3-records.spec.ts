// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { writeFileSync } from "node:fs";
import { cell, expect, message, out, test } from "./app";

test("a messy German file comes in whole, and is read again after a change", async ({ tp }) => {
  const { page, run, answer } = tp;
  const file = out("Preisliste.csv");
  const body = (n: string) =>
    `\ufeffProduct;Preis;Zutaten;Code\r\nApfelmus "Boskoop";4,50 €;Äpfel (98%), Zucker;00123\r\n${n};1.299,00 €;Haselnüsse;00124\r\n\r\n;;;\r\n`;
  writeFileSync(file, body("Nusscreme"));
  await page.keyboard.press("Control+2");
  await answer(file);
  await run("importFile");
  const d = page.getByRole("dialog");
  await expect(d).toContainText("2 rows, 4 columns");
  await expect(d).toContainText("00123");
  await d.getByRole("button", { name: "Import", exact: true }).click();
  await expect(await cell(page, "Product", 1)).toContainText('Apfelmus "Boskoop"');
  writeFileSync(file, body("Mandelcreme"));
  await page.getByRole("button", { name: /^Read Preisliste.csv again/ }).click();
  await expect(await cell(page, "Product", 2)).toContainText("Mandelcreme");
});

test("cells are pasted, edited, undone and found", async ({ tp }) => {
  const { page, run } = tp;
  await page.keyboard.press("Control+2");
  await run("openDialog", { kind: "paste" });
  await page.getByRole("dialog").getByRole("textbox").first().fill("Name\tQty\nBolt\t10\nNut\t20\nWasher\t30");
  await page.getByRole("button", { name: "Add 3 rows" }).click();
  await (await cell(page, "Qty", 2)).click();
  await page.keyboard.type("25");
  await page.keyboard.press("Enter");
  await expect(await cell(page, "Qty", 2)).toContainText("25");
  await page.keyboard.press("Control+z");
  await expect(await cell(page, "Qty", 2)).toContainText("20");
  await page.getByLabel("Find in this table").fill("wash");
  await expect(await cell(page, "Name", 1)).toContainText("Washer");
  await page.keyboard.press("Escape");
});

test("hostile and broken files are refused in plain words", async ({ tp }) => {
  const { page, run, answer } = tp;
  const files: [string, string | Buffer, string][] = [
    ["empty.csv", "", "importFile"],
    ["zip.xlsx", Buffer.from("PK\x03\x04 broken"), "importFile"],
    ["evil.tagpress", '{"objects":[{"x":1e999}]}', "openFile"],
    ["deep.tagpress", "[".repeat(50000), "openFile"],
  ];
  for (const [name, body, how] of files) {
    writeFileSync(out(name), body);
    await answer(out(name));
    await run(how);
    await expect(page.locator("[data-message=error], [role=dialog] .text-stop, [role=dialog] [role=alert]").first(), name).toBeVisible();
    await page.keyboard.press("Escape");
    const close = message(page).getByRole("button", { name: "Close this message" });
    if (await close.count()) await close.click();
  }
  // Markup in a cell stays text.
  await run("openDialog", { kind: "paste" });
  await page.getByRole("dialog").getByRole("textbox").first().fill("Name\n<img src=x onerror=window.__owned=1>");
  await page.getByRole("button", { name: /^Add 1 row/ }).click();
  await expect(await cell(page, "Name", 1)).toContainText("<img src=x");
  expect(await page.evaluate(() => "__owned" in window)).toBe(false);
});
