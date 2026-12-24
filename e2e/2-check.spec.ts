// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { existsSync, rmSync, writeFileSync } from "node:fs";
import { cell, expect, message, out, pdf, test } from "./app";

type O = { name: string; type: string };
const spoil = (page: import("@playwright/test").Page, patch: Record<string, object>) =>
  page.evaluate((patch) => {
    const tp = (window as unknown as { __tp: { change: (f: (d: { objects: O[] }) => object) => void } }).__tp;
    tp.change((d) => ({ ...d, objects: d.objects.map((o) => ({ ...o, ...(patch[o.name] ?? {}) })) }));
  }, patch);

test("the check finds planted faults on every row and corrects them", async ({ tp }) => {
  const { page, starter } = tp;
  await starter("ingredients");
  await spoil(page, {
    Ingredients: { text: "Ingredients: {Ingredients}", size: 5.6 },
    Batch: { text: "Best before {Made|add:9m|date:MM.yyyy}" },
    "Shop code": { w: 25, x: 45 },
  });
  await page.keyboard.press("Control+3");
  const found = page.getByLabel("What was found");
  await page.getByRole("switch", { name: /Small maker/ }).click();
  for (const t of ["Write “Best before end”", "Ingredients are too small", /^To put right: Not emphasised/, "No batch or lot number"])
    await expect(found.getByRole("heading", { name: t })).toBeVisible({ timeout: 20000 });
  await expect(found).toContainText("The Contains column leaves out nuts");
  // Flags on the label belong to the row on screen: row 1 has no allergens at all.
  await page.keyboard.press("PageDown");
  await expect(page.getByText("Row 2 of 6")).toBeVisible();
  for (const fix of ["Make it large enough", "Set allergens in bold", "Add the word"]) {
    await found.getByRole("button", { name: fix, exact: true }).click();
    await expect(found.getByRole("button", { name: fix, exact: true })).toHaveCount(0, { timeout: 15000 });
  }
  await expect(found.getByRole("status")).toContainText("2 things to put right");
  // One step back brings the fault back.
  await message(page).getByRole("button", { name: "Undo" }).click();
  await expect(found.getByRole("heading", { name: /Best before end/ })).toBeVisible({ timeout: 15000 });
  const wear = page.getByLabel("Barcode after damage");
  await expect(wear.getByRole("img")).toHaveCount(7, { timeout: 40000 });
  await wear.getByRole("button", { name: /Make it stronger/ }).click({ timeout: 40000 });
  await expect(message(page)).toContainText("mm wide instead of 25");
});

test("the check can be saved, and says what it is not", async ({ tp }) => {
  const { page, starter, answer } = tp;
  await starter("ingredients");
  await page.keyboard.press("Control+3");
  await expect(page.getByLabel("What was found")).toContainText("This is not legal advice", { timeout: 20000 });
  // The parts on the left belong to the label on screen, with its own number from the counter.
  const parts = page.getByLabel("What the label is for");
  const batch = async () => Number((await parts.textContent())?.match(/Batch (\d{4})/)?.[1]);
  const first = await batch();
  await page.keyboard.press("PageDown");
  await expect.poll(batch, { timeout: 10000 }).toBe(first + 1);
  const file = out("check.pdf");
  rmSync(file, { force: true });
  await answer(file);
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save this check as PDF" }).click();
  await expect(message(page)).toContainText("Saved the check", { timeout: 40000 });
  const p = pdf(file);
  expect(p.pages[0]).toMatchObject({ w: 210, h: 297 });
  // The label is on the sheet at its true size, so its barcode reads.
  expect(p.pages[0]?.codes).toContain("2000000000022");
});

test("a new allergen since the last print is reported", async ({ tp }) => {
  const { page, starter, answer, run } = tp;
  await starter("ingredients");
  await answer(out("before.pdf"));
  await run("exportLabel", "pdf");
  await expect(message(page)).toContainText("Saved 6 labels", { timeout: 20000 });
  await page.keyboard.press("Control+2");
  await (await cell(page, "Ingredients", 1)).click();
  await page.keyboard.press("F2");
  await page.keyboard.press("End");
  await page.keyboard.type(" Whole milk.");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Control+3");
  const found = page.getByLabel("What was found");
  await expect(found).toContainText("Allergens changed since your last print", { timeout: 20000 });
  await expect(found).toContainText("Fig & Orange now holds milk");
  await page.keyboard.press("Control+2");
  await page.getByRole("button", { name: /^Undo / }).click();
});

test("a photo of a print is matched to its row, and a stranger is not", async ({ tp }) => {
  const { page, starter, answer, run } = tp;
  await starter("ingredients");
  await answer(process.cwd());
  await answer(out("").replace(/\\$/, ""));
  await page.evaluate(() => (window as unknown as { __answers: unknown[] }).__answers.shift());
  await run("exportLabel", "png");
  await expect(message(page)).toContainText("Saved 6 pictures", { timeout: 20000 });
  await page.keyboard.press("Control+3");
  const png = await page.evaluate(
    async () => (await (window as unknown as { __tp: { ipc: { history: () => Promise<{ id: number }[]> } } }).__tp.ipc.history()).length,
  );
  expect(png).toBeGreaterThan(0);
  const { readdirSync } = await import("node:fs");
  const photo = readdirSync(out("")).find((f) => /Caramel.*\.png$|2.*\.png$/.test(f));
  await answer(out(photo ?? ""));
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: /photo/ }).click();
  await expect(page.getByText("The print reads correctly")).toBeVisible({ timeout: 20000 });
  await expect(page.getByText(/Belongs to row \d/)).toBeVisible();
  // A file that only pretends to be a picture.
  writeFileSync(out("fake.png"), "not a picture");
  await answer(out("fake.png"));
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: /photo/ }).click();
  await expect(message(page)).toContainText("not a photo Tagpress can read");
  expect(existsSync(out("fake.png"))).toBe(true);
});
