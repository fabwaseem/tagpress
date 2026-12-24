// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Attach to the running app through WebView2's debugging port.
import { chromium } from "@playwright/test";
export async function attach({ width = 1440, height = 900, scale = 1, quick = false } = {}) {
  const browser = await chromium.connectOverCDP("http://127.0.0.1:9349");
  const find = () =>
    browser
      .contexts()
      .flatMap((c) => c.pages())
      .find((p) => /localhost:1449|tauri/.test(p.url()) && p.url().includes("quick") === quick);
  let page = find();
  for (let i = 0; !page && i < 25; i++) {
    await new Promise((r) => setTimeout(r, 200));
    page = find();
  }
  if (!page) throw new Error("Tagpress is not running with its test port open.");
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  const cdp = await page.context().newCDPSession(page);
  if (!quick) await cdp.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false });
  page.setDefaultTimeout(6000);
  return { browser, page, cdp, errors };
}
export const answer = (page, v) =>
  page.evaluate((x) => {
    window.__answers = [...(window.__answers ?? []), x];
  }, v);
