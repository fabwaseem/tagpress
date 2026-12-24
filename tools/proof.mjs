// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Read the files written by `cargo test --test proof` with programs that share no code with Tagpress:
// zxing-cpp (decoder), Zebrash (ZPL) and MuPDF (PDF). Run: node tools/proof.mjs
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, rmSync } from "node:fs";
import { ready } from "zpl-renderer-js";
import { readBarcodes } from "zxing-wasm/reader";

const dir = ".fixtures/proof";
const list = JSON.parse(readFileSync(`${dir}/codes.json`, "utf8"));
const formats = { code128: "Code128", gs1128: "Code128", ean13: "EAN13", ean8: "EAN8", upca: "UPCA", upce: "UPCE", itf: "ITF", itf14: "ITF", code39: "Code39", qr: "QRCode", datamatrix: "DataMatrix", gs1datamatrix: "DataMatrix" };
const read = async (png, kind) => {
  const r = await readBarcodes(png, { tryHarder: true, tryRotate: true, formats: [formats[kind]], maxNumberOfSymbols: 1, textMode: "Plain" });
  return r[0]?.text ?? null;
};
// zxing-cpp reports the long number behind a UPC-E.
const long = (s) => {
  const [n, a, b, c, d, e, x, k] = s;
  const body = x <= "2" ? `${a}${b}${x}0000${c}${d}${e}` : x === "3" ? `${a}${b}${c}00000${d}${e}` : x === "4" ? `${a}${b}${c}${d}00000${e}` : `${a}${b}${c}${d}${e}0000${x}`;
  return `0${n}${body}${k}`;
};
const same = (got, want, kind) =>
  got !== null && (got === want || (kind === "upca" && got === `0${want}`) || (kind === "upce" && got === long(want)) || (kind.startsWith("gs1") && got.replace(/^\x1d/, "") === want));
let bad = 0;
const fail = (...m) => {
  bad++;
  if (bad < 40) console.log("FAIL", m[0], m[1].name, m[1].kind, m[1].dpi, m[1].turn, m[1].human, JSON.stringify(m[1].reads), JSON.stringify(m[2]));
};
const count = { png: 0, pdf: 0, zpl: 0, native: 0, tspl: 0, tsplNative: 0 };

const png = async () => {
  for (const c of list) {
    const got = await read(readFileSync(`${dir}/${c.name}.png`), c.kind);
    same(got, c.reads, c.kind) ? count.png++ : fail("png", c, got);
  }
};
const pdf = async () => {
  const pages = `${dir}/pages`;
  if (existsSync(pages)) rmSync(pages, { recursive: true });
  execFileSync("python", ["-W", "ignore", "tools/proof_pdf.py", "render", `${dir}/codes.pdf`, pages]);
  for (const [i, c] of list.entries()) {
    const got = await read(readFileSync(`${pages}/${i}.png`), c.kind);
    same(got, c.reads, c.kind) ? count.pdf++ : fail("pdf", c, got);
  }
  rmSync(pages, { recursive: true });
};
const zpl = async () => {
  const { api } = await ready;
  for (const c of list.filter((c) => c.zpl)) {
    const img = await api.zplToBase64Async(readFileSync(`${dir}/${c.name}.zpl`, "utf8"), 84, 84, 8);
    const got = await read(Buffer.from(img, "base64"), c.kind);
    if (same(got, c.reads, c.kind)) {
      count.zpl++;
      count.native += /\^B[C2E38AU]/.test(readFileSync(`${dir}/${c.name}.zpl`, "utf8")) ? 1 : 0;
    } else fail("zpl", c, got);
  }
};
// What a TSC printer would put on the label: its bitmap as a picture, its BARCODE text read back by hand.
const tspl = async () => {
  for (const c of list.filter((c) => c.zpl)) {
    const b = readFileSync(`${dir}/${c.name}.tspl`);
    const t = b.toString("latin1");
    const n = /BARCODE \d+,\d+,"(\w+)",\d+,0,\d+,\d+,\d+,"([^"]*)"/.exec(t);
    let got = null;
    if (n) {
      got = n[1] === "128M" ? c128(n[2]) : [...n[2]].length + 1 === c.reads.length && c.reads.startsWith(n[2]) ? c.reads : n[2];
    } else {
      const m = /BITMAP (\d+),(\d+),(\d+),(\d+),0,/.exec(t);
      if (!m) {
        fail("tspl", c, "no bitmap");
        continue;
      }
      const [w, h] = [Number(m[3]), Number(m[4])];
      const at = m.index + m[0].length;
      const pad = 40;
      const [W, H] = [w * 8 + pad * 2, h + pad * 2];
      const data = new Uint8ClampedArray(W * H * 4).fill(255);
      for (let y = 0; y < h; y++)
        for (let x = 0; x < w * 8; x++)
          if (!((b[at + y * w + (x >> 3)] >> (7 - (x & 7))) & 1)) {
            const i = ((y + pad) * W + x + pad) * 4;
            data[i] = data[i + 1] = data[i + 2] = 0;
          }
      got = await read({ data, width: W, height: H }, c.kind);
    }
    if (same(got, c.reads, c.kind)) {
      count.tspl++;
      count.tsplNative += n ? 1 : 0;
    } else fail("tspl", c, got);
  }
};
// Code 128 written the way TSPL's 128M takes it, from its manual: !103-!105 start, !099-!101 change set, !102 FNC1.
const c128 = (s) => {
  let set = "";
  let out = "";
  for (let i = 0; i < s.length; ) {
    if (s[i] === "!") {
      const k = s.slice(i + 1, i + 4);
      i += 4;
      if (k === "102") out += out ? "\x1d" : "";
      else set = { 103: "A", 104: "B", 105: "C", 101: "A", 100: "B", "099": "C" }[k];
    } else if (set === "C") {
      out += s.slice(i, i + 2);
      i += 2;
    } else out += s[i++];
  }
  return out;
};
await Promise.all([png(), pdf(), zpl(), tspl()]);
console.log(`${list.length} codes: ${count.png} read from PNG, ${count.pdf} from PDF, ${count.zpl} of ${list.filter((c) => c.zpl).length} from ZPL (${count.native} drawn by the printer)`);
console.log(`TSPL: ${count.tspl} of ${list.filter((c) => c.zpl).length} right (${count.tsplNative} drawn by the printer)`);
console.log(execFileSync("python", ["-W", "ignore", "tools/proof_pdf.py", "sheets", dir], { encoding: "utf8" }).trim());
process.exit(bad ? 1 : 0);
