// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Pages of a PDF as an outsider sees them: sizes from MuPDF, barcodes from zxing-cpp.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { readBarcodes } from "zxing-wasm/reader";
const dir = mkdtempSync(join(tmpdir(), "tagpress-pdf-"));
try {
  const sizes = JSON.parse(execFileSync("python", ["-X", "utf8", "tools/proof_pdf.py", "pages", process.argv[2], dir], { encoding: "utf8" }));
  const pages = [];
  for (const [i, [w, h]] of sizes.entries()) {
    const codes = await readBarcodes(readFileSync(join(dir, `${i}.png`)), { tryHarder: true, tryRotate: true, maxNumberOfSymbols: 200, textMode: "Plain" });
    pages.push({ w, h, codes: codes.map((c) => c.text).sort() });
  }
  console.log(JSON.stringify({ pages }));
} finally {
  rmSync(dir, { recursive: true });
}
