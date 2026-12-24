// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { blank, expect, message, out, test } from "./app";

test("first run: a ready-made label opens with sample records", async ({ tp }) => {
  const { page } = tp;
  await expect(page.getByRole("button", { name: / mm / })).toHaveCount(12);
  await page.getByRole("button", { name: /^Jar front/ }).click();
  await expect(page.getByRole("img", { name: "Record 1" })).toBeVisible();
  await expect(page.locator("[data-checks]")).toHaveAttribute("data-checks", /^0,/);
  await expect(page.locator("[data-strip]")).toContainText("of 6");
  await page.keyboard.press("PageDown");
  await expect(page.getByRole("textbox", { name: "Record" })).toHaveValue("2");
});

test("objects are added, moved by mouse and keys, undone and saved by themselves", async ({ tp }) => {
  const { page } = tp;
  await blank(tp, "Test label");
  const canvas = page.locator("[data-canvas]");
  await expect(canvas).toBeVisible();
  await canvas.focus();
  await page.keyboard.press("r");
  const x = page.getByLabel("From the left");
  await expect(x).toBeVisible();
  const x0 = Number(await x.inputValue());
  await canvas.focus();
  await page.keyboard.press("Shift+ArrowLeft");
  await expect(x).toHaveValue(String(Math.round((x0 - 5) * 100) / 100));
  await page.keyboard.press("Control+z");
  await expect(x).toHaveValue(String(x0));
  // Typing a size with a sum.
  await page.getByLabel("Width", { exact: true }).fill("10+5");
  await page.keyboard.press("Enter");
  await expect(page.getByLabel("Width", { exact: true })).toHaveValue("15");
  // Dragging the box itself.
  const box = await page.locator("[data-canvas] svg [data-piece]").first().boundingBox();
  if (!box) throw new Error("nothing drawn");
  await page.mouse.move(box.x + 3, box.y + 3);
  await page.mouse.down();
  await page.mouse.move(box.x + 43, box.y + 23, { steps: 6 });
  await page.mouse.up();
  await expect(x).not.toHaveValue(String(x0));
  const moved = await x.inputValue();
  await page.waitForTimeout(900);
  await page.reload({ timeout: 30000 });
  await page.getByRole("button", { name: "Open Test label" }).click();
  await page.locator("[data-canvas]").focus();
  await page.keyboard.press("Tab");
  await expect(x).toHaveValue(moved);
});

test("every barcode kind is drawn without a complaint", async ({ tp }) => {
  const { page } = tp;
  for (const kind of [
    "code128",
    "gs1128",
    "ean13",
    "ean8",
    "upca",
    "upce",
    "itf",
    "itf14",
    "code39",
    "qr",
    "datamatrix",
    "gs1datamatrix",
  ]) {
    await blank(tp);
    await page.keyboard.press("Control+k");
    const name = await page.evaluate(async (k) => (await import("/src/features/designer/kinds.ts" as string)).SYMBOLOGIES[k].name, kind);
    await page.keyboard.type(`Add ${name}`);
    await page.keyboard.press("Enter");
    await expect(page.getByLabel("Barcode data")).toBeVisible();
    await expect(page.locator("[data-checks]"), kind).toHaveAttribute("data-checks", /^0,/);
  }
  // A wrong check digit is refused with the right one named.
  await page.keyboard.press("Control+k");
  await page.keyboard.type("Add EAN-13");
  await page.keyboard.press("Enter");
  await page.getByLabel("Barcode data").fill("4006381333932");
  await expect(page.locator("[data-checks]")).toHaveAttribute("data-checks", /^[1-9]/);
  await expect(page.getByLabel("Settings of what is selected")).toContainText("1");
});

test("pictures, symbols and a label file that travels", async ({ tp }) => {
  const { page, run, answer } = tp;
  await blank(tp);
  await page.locator("[data-canvas]").focus();
  await page.keyboard.press("s");
  await page.getByRole("dialog").getByRole("textbox").fill("milk");
  await page.getByRole("dialog").getByRole("button", { name: "Milk" }).first().click();
  await expect(page.getByRole("slider", { name: "Line weight" })).toBeVisible();
  await page.locator("[data-canvas]").focus();
  await page.keyboard.press("p");
  await answer(`${process.cwd()}\\.fixtures\\files\\tomato.png`);
  await page.getByRole("dialog").getByRole("button", { name: "Choose a file" }).click();
  await expect(page.locator("[data-canvas] image")).toHaveCount(1);
  const file = out("travel.tagpress");
  await answer(file);
  await run("exportLabel", "file");
  await expect(message(page)).toContainText("Saved a copy");
  await run("openFile", file);
  await expect(page.locator("[data-canvas] image")).toHaveCount(1);
});
