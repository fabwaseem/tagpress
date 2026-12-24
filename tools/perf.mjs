// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// How long everyday actions take in the release program, on the page and in Rust. Run while tools/measure.ps1 has left it open.
import { cpus } from "node:os";
import { attach } from "./cdp.mjs";
const { page, browser } = await attach();
page.setDefaultTimeout(60000);
const cdp = await page.context().newCDPSession(page);
await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
const sum = (t) => { t.sort((a, b) => a - b); return `median ${t[t.length >> 1].toFixed(0)} ms, slowest ${t.at(-1).toFixed(0)} ms, ${t.length} times`; };
const rust = (cmd, args) => page.evaluate(async ([cmd, args]) => {
  const T = window.__TAURI_INTERNALS__;
  if (args.progress) args.progress = `__CHANNEL__:${T.transformCallback(() => {})}`;
  const t = performance.now();
  const r = await T.invoke(cmd, args);
  return [performance.now() - t, r];
}, [cmd, args]);
/** From the key press to the frame that shows its effect. */
const keys = async (key, n, read) => {
  const times = [];
  for (let i = 0; i < n; i++) {
    const t = page.evaluate(([read]) => new Promise((ok) => {
      const now = () => { const e = document.querySelector(read); return e?.value ?? e?.innerHTML; };
      const before = now();
      let from = 0;
      const look = () => (now() !== before ? requestAnimationFrame(() => ok(performance.now() - from)) : requestAnimationFrame(look));
      addEventListener("keydown", (e) => { from = e.timeStamp; look(); }, { once: true, capture: true });
    }), [read]);
    await page.waitForTimeout(30);
    await page.keyboard.press(key);
    times.push(await t);
    await page.waitForTimeout(120);
  }
  return sum(times);
};
const busy = () => { const c = cpus().map((x) => x.times); return [c.reduce((a, t) => a + t.idle, 0), c.reduce((a, t) => a + t.user + t.nice + t.sys + t.idle + t.irq, 0)]; };
const from = busy();
const [, starter] = await rust("starter_use", { id: "ingredients" }).catch(async () => [0, (await rust("designs", {}))[1][0].design]);
await page.reload();
await page.getByRole("button", { name: `Open ${starter.name}` }).click();
await page.locator("[data-canvas]").waitFor();
await page.waitForTimeout(1500);
console.log("next record, label redrawn:", await keys("PageDown", 5, "[data-canvas] svg"));
await page.locator("[data-canvas]").focus();
await page.keyboard.press("Tab");
await page.getByLabel("From the left").waitFor();
console.log("nudge an object:", await keys("ArrowRight", 15, '[aria-label="From the left"]'));
const rows = Array.from({ length: 10000 }, (_, i) => [`Product ${i}`, `TAG-${100000 + i}`, "2.50", "Ingredients: Sugar, milk, wheat flour, hazelnuts"]);
const [made, table] = await rust("table_new", { title: "Ten thousand", columns: ["Name", "SKU", "Price", "Ingredients"], rows });
console.log("add 10,000 rows:", made.toFixed(0), "ms");
const find = [];
for (let i = 0; i < 8; i++) find.push((await rust("lines", { table: table.id, find: `${1234 + i * 7}`, sort: null, offset: 0, limit: 100 }))[0]);
console.log("find in 10,000 rows:", sum(find));
const request = (rows, d = starter) => ({ design: d, rows, copies: { type: "same", n: 1 }, printer: "", start: 0, output: null, plain: null, skipBad: false });
const many = { ...starter, id: "", name: "Many", table: table.id, objects: starter.objects.map((o) => (o.type === "barcode" ? { ...o, symbology: "code128", data: "{SKU}" } : o.type === "text" ? { ...o, text: o.name === "Product" ? "{Name}" : o.name === "Ingredients" ? "{Ingredients}" : "Best before 01.02.2027" } : o)) };
for (const [what, wear] of [["check 6 labels", false], ["wear out their barcodes", true]]) {
  const t = [];
  for (let i = 0; i < 3; i++) t.push((await rust("proof_labels", { request: request({ type: "all", table: starter.table }), at: 0, wear, job: 900 + i, progress: true }).catch((e) => { throw new Error(JSON.stringify(e)); }))[0]);
  console.log(`${what}:`, sum(t));
}
const [ms, big] = await rust("proof_labels", { request: request({ type: "all", table: table.id }, many), at: 0, wear: false, job: 950, progress: true });
console.log(`check a list of 10,000: ${(ms / 1000).toFixed(1)} s, looked at ${big.looked} of ${big.records}`);
const to = busy();
console.log(`processor in use meanwhile: ${(100 - (100 * (to[0] - from[0])) / (to[1] - from[1])).toFixed(0)} % of ${cpus().length} threads`);
await browser.close();
