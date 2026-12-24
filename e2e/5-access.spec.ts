// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { readFileSync } from "node:fs";
import { expect, type Tp, test } from "./app";

const axe = readFileSync("node_modules/axe-core/axe.min.js", "utf8");
async function clean(tp: Tp, where: string) {
  await tp.page.waitForTimeout(350);
  await tp.page.evaluate(axe);
  const bad = await tp.page.evaluate(async () => {
    const a = (
      window as unknown as {
        axe: {
          run: (c: object, o: object) => Promise<{ violations: { id: string; nodes: { target: string[]; failureSummary: string }[] }[] }>;
        };
      }
    ).axe;
    // The label itself is the user's own work, whatever its colours.
    const r = await a.run({ exclude: ["svg[role=img]"] }, { runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] });
    return r.violations.flatMap((v) =>
      v.nodes.slice(0, 4).map((n) => `${v.id}: ${n.target.join(" ")} ${n.failureSummary.split("\n")[1] ?? ""}`),
    );
  });
  expect.soft(bad, where).toEqual([]);
}

for (const theme of ["light", "dark"])
  test(`no automatic accessibility fault on any screen, ${theme}`, async ({ tp }) => {
    test.setTimeout(120_000);
    const { page, run, starter } = tp;
    await run("setting", "theme", theme);
    await clean(tp, "labels");
    await starter("ingredients");
    await clean(tp, "designer");
    await page.locator("[data-canvas]").focus();
    await page.keyboard.press("Tab");
    await clean(tp, "designer with an object");
    await page.keyboard.press("Control+2");
    await clean(tp, "records");
    await page.keyboard.press("Control+3");
    await expect(page.getByLabel("Barcode after damage")).toBeVisible({ timeout: 40000 });
    await clean(tp, "check");
    await page.keyboard.press("Control+4");
    await expect(page.locator("[data-total]")).toHaveText(/label/, { timeout: 20000 });
    await clean(tp, "print");
    await page.keyboard.press("Control+5");
    await clean(tp, "history");
    for (const kind of ["settings", "paste", "newTable", "counters", "keys"]) {
      await run("openDialog", { kind });
      await clean(tp, kind);
      await page.keyboard.press("Escape");
      await expect(page.getByRole("dialog")).toHaveCount(0);
    }
    const canvas = page.locator("[data-canvas]");
    const tool = async (key: string) => {
      await canvas.focus();
      await page.keyboard.press(key);
    };
    const printer = async () => {
      await run("go", "print");
      await page.getByRole("button", { name: "Printer settings and lining up" }).click();
    };
    const symbols = async () => {
      await starter("small-price");
      await tool("s");
    };
    for (const [name, press] of [
      ["size", () => run("newLabel")],
      ["symbols", symbols],
      ["pictures", () => tool("p")],
      ["palette", () => page.keyboard.press("Control+k")],
      ["printer", printer],
    ] as const) {
      await press();
      await expect(page.getByRole("dialog").first(), name).toBeVisible();
      await clean(tp, name);
      await page.keyboard.press("Escape");
      await expect(page.getByRole("dialog")).toHaveCount(0);
    }
    await run("setting", "theme", "light");
  });

test("the whole job by keyboard alone", async ({ tp }) => {
  test.setTimeout(90_000);
  const { page } = tp;
  const focus = () =>
    page.evaluate(() => (document.activeElement as HTMLElement)?.getAttribute("aria-label") ?? document.activeElement?.textContent ?? "");
  const tabTo = async (name: RegExp, most = 80) => {
    for (let i = 0; i < most; i++) {
      if (name.test(await focus())) return;
      await page.keyboard.press("Tab");
    }
    throw new Error(`Tab never reached ${name}`);
  };
  await page.keyboard.press("Control+1");
  await tabTo(/^Small price sticker/);
  await page.keyboard.press("Enter");
  await expect(page.locator("[data-canvas]")).toBeVisible();
  await tabTo(/Label design area/);
  await page.keyboard.press("Tab");
  await expect(page.getByLabel("From the left")).toBeVisible();
  await page.keyboard.press("ArrowRight");
  // Out of the design area again, without a trap.
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+3");
  await expect(page.getByLabel("What was found").getByRole("status")).toContainText(/Fit to print|put right/, { timeout: 20000 });
  await tabTo(/^Go to Print/);
  await page.keyboard.press("Enter");
  await expect(page.locator("[data-total]")).toHaveText("6 labels", { timeout: 20000 });
  await tabTo(/^Print$/);
  // A dialog holds the focus and gives it back.
  await page.keyboard.press("Control+,");
  await expect(page.getByRole("dialog")).toBeVisible();
  for (let i = 0; i < 25; i++) {
    await page.keyboard.press("Tab");
    expect(await page.evaluate(() => !!document.activeElement?.closest("[role=dialog], [data-base-ui-focus-guard], body > span"))).toBe(
      true,
    );
  }
  await page.keyboard.press("Escape");
  await expect.poll(focus).toMatch(/^Print$/);
});

test("nothing is cut off in a small window, at 150 %, or with high contrast", async ({ tp }) => {
  test.setTimeout(90_000);
  const { page, starter, size, cdp } = tp;
  await starter("ingredients");
  for (const [w, h, s] of [
    [1024, 700, 1],
    [960, 600, 1.5],
    [2560, 1440, 1],
  ] as const) {
    await size(w, h, s);
    for (const k of ["1", "2", "3", "4", "5"]) {
      await page.keyboard.press(`Control+${k}`);
      await page.waitForTimeout(500);
      const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      expect(wide, `screen ${k} at ${w}`).toBeLessThanOrEqual(0);
      const main = page.locator("[data-main]").last();
      if (await main.count()) await expect(main, `screen ${k} at ${w}`).toBeInViewport({ ratio: 0.95 });
    }
  }
  await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
  await size(1440, 900);
  await page.keyboard.press("Control+3");
  await page.waitForTimeout(600);
  // What is current must differ from what is not, in the colours Windows gives.
  const fills = await page
    .getByRole("navigation", { name: "Screens" })
    .getByRole("button")
    .evaluateAll((b) => b.map((x) => getComputedStyle(x).backgroundColor));
  expect(new Set(fills).size).toBe(2);
  await page.screenshot({ path: ".fixtures/look/contrast.png" });
  await cdp.send("Emulation.setEmulatedMedia", { features: [] });
});
