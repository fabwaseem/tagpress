// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Pictures of every main screen for docs/screenshots. The test app must be running (tools/restart.ps1 -Clean).
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { attach } from "./cdp.mjs";
const out = process.argv[2] ?? "docs/screenshots";
const sizes = process.argv[3] ? [process.argv[3].split("x").map(Number)] : [[1440, 900, 1]];
mkdirSync(out, { recursive: true });
const { page, browser } = await attach();
const cdp = await page.context().newCDPSession(page);
await page.waitForFunction(() => window.__tp);
const run = (f, ...a) => page.evaluate(async ([f, a]) => { await window.__tp[f](...a); }, [f, a]);
const settle = async (ms = 700) => {
  await page.waitForTimeout(ms);
  await page.waitForFunction(() => !document.querySelector(".waiting"), null, { timeout: 20000 }).catch(() => {});
  await page.waitForTimeout(250);
};
// A small shop's shelf: a few labels, and a print or two in the history.
if (!(await page.evaluate(async () => (await window.__tp.ipc.designs()).length))) {
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: sizes[0][0], height: sizes[0][1], deviceScaleFactor: 1, mobile: false });
  await run("setting", "theme", "light");
  await settle(1500);
  await page.screenshot({ path: `${out}/0-first-run-light.png` });
  await page.reload();
  await page.waitForFunction(() => window.__tp);
  for (const id of ["shipping", "swing-tag", "shelf-price", "jar", "small-price", "ingredients"]) {
    await run("takeStarter", id);
    await settle(900);
    if (id === "ingredients" || id === "shipping") {
      await page.evaluate((f) => { window.__answers = [f]; }, resolve(`.fixtures/${id}.pdf`));
      await run("exportLabel", "pdf");
      await page.waitForFunction(() => /Saved/.test(document.querySelector("[data-message]")?.textContent ?? ""), null, { timeout: 40000 });
      await page.locator("[data-message]").getByRole("button", { name: "Close this message" }).click();
    }
  }
}
for (const [width, height, deviceScaleFactor = 1] of sizes) {
  await cdp.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor, mobile: false });
  for (const theme of ["light", "dark"]) {
    const tag = `${theme}${process.argv[3] ? `-${width}x${height}` : ""}`;
    const shot = async (n) => { await settle(); await page.screenshot({ path: `${out}/${n}-${tag}.png` }); };
    await run("setting", "theme", theme);
    await run("closeDesign").catch(() => {});
    await run("go", "labels");
    await shot("1-labels");
    const first = await page.evaluate(async () => (await window.__tp.ipc.designs()).find((d) => d.design.name.startsWith("Ingredients"))?.design);
    if (first) await run("openDesign", first); else await run("takeStarter", "ingredients");
    await page.locator("[data-canvas]").waitFor();
    await page.keyboard.press("PageDown");
    await shot("2-designer");
    await page.keyboard.press("Control+2");
    await shot("3-records");
    await page.keyboard.press("Control+3");
    await page.waitForSelector("text=/barcode, .* of 21/", { timeout: 40000 });
    await page.waitForFunction(() => /looked at/.test(document.querySelector("[aria-label='What was found'] [role=status]")?.textContent ?? ""));
    await shot("4-check");
    await page.keyboard.press("Control+4");
    await page.waitForFunction(() => /label/.test(document.querySelector("[data-total]")?.textContent ?? ""), null, { timeout: 30000 });
    await shot("5-print");
    await page.keyboard.press("Control+5");
    await shot("6-history");
    await run("openDialog", { kind: "settings" });
    await shot("7-settings");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    await settle(200);
  }
}
await run("setting", "theme", "light");
await cdp.send("Emulation.clearDeviceMetricsOverride");
await browser.close();
