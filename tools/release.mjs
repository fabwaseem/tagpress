// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Looks at the release program that tools/measure.ps1 left open: content policy, console, development hooks, every screen.
import { attach } from "./cdp.mjs";
const { page, browser, errors } = await attach();
page.setDefaultTimeout(30000);
await page.reload();
await page.getByRole("navigation", { name: "Screens" }).waitFor();
const out = {
  url: page.url(),
  hooks: await page.evaluate(() => typeof window.__tp),
};
for (const s of ["Records", "Check", "Print", "History", "Labels"]) {
  await page.getByRole("navigation", { name: "Screens" }).getByRole("button", { name: s, exact: true }).click();
  await page.waitForTimeout(1200);
}
out.errorsOnScreens = [...errors];
out.fonts = await page.evaluate(() => [...document.fonts].filter((f) => f.status === "loaded").map((f) => `${f.family} ${f.weight}`));
out.policy = await page.evaluate(async () => {
  const broken = [];
  addEventListener("securitypolicyviolation", (e) => broken.push(e.effectiveDirective));
  const s = document.createElement("script");
  s.textContent = "window.__inline = 1";
  document.body.append(s);
  // From a timer: the debugger lifts this rule for the call it makes itself.
  const evaluated = await new Promise((ok) => setTimeout(() => { try { new Function("return 1")(); ok("ran"); } catch { ok("refused"); } }, 50));
  const reached = await fetch("https://example.com").then(() => "reached", () => "refused");
  await new Promise((r) => setTimeout(r, 300));
  s.remove();
  return { inline: window.__inline ? "ran" : "refused", evaluated, fetch: reached, broken };
});
console.log(JSON.stringify(out, null, 1));
await browser.close();
