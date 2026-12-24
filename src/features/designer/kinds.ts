// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { queries } from "@/app/query";
import type { BarcodeKind, Obj, SymbolGroup } from "@/lib/ipc";

export const FIGURES = {
  rect: "Box",
  ellipse: "Ellipse",
  line: "Line",
  triangle: "Triangle",
  hexagon: "Hexagon",
  star: "Star",
  burst: "Burst",
  arrow: "Arrow",
} as const;

export const SYMBOLOGIES: Record<
  BarcodeKind["symbology"],
  { name: string; use: string; sample: string; w: number; h: number; hint: string }
> = {
  ean13: {
    name: "EAN-13",
    use: "Products in shops, most of the world",
    sample: "5901234123457",
    w: 38.6,
    h: 24,
    hint: "12 or 13 digits. The check digit is added for you.",
  },
  upca: {
    name: "UPC-A",
    use: "Products in shops, USA and Canada",
    sample: "036000291452",
    w: 38.6,
    h: 24,
    hint: "11 or 12 digits. The check digit is added for you.",
  },
  code128: {
    name: "Code 128",
    use: "Stock, assets and orders",
    sample: "TAG-0042",
    w: 48,
    h: 16,
    hint: "Any plain letters, numbers and signs.",
  },
  qr: {
    name: "QR code",
    use: "Web addresses and longer text",
    sample: "https://example.com",
    w: 22,
    h: 22,
    hint: "Any text. Shorter text gives larger squares.",
  },
  gs1128: {
    name: "GS1-128",
    use: "Batches, dates and weights",
    sample: "(01)09501101530003(10)LOT42",
    w: 72,
    h: 18,
    hint: "Codes in brackets, such as (01) for the product and (10) for the batch.",
  },
  datamatrix: { name: "Data Matrix", use: "Very small labels", sample: "TAG-0042", w: 14, h: 14, hint: "Any text." },
  gs1datamatrix: {
    name: "GS1 DataMatrix",
    use: "Medicine and fresh food",
    sample: "(01)09501101530003(17)271231(10)LOT42",
    w: 16,
    h: 16,
    hint: "Codes in brackets, such as (17) for the expiry date as YYMMDD.",
  },
  itf14: {
    name: "ITF-14",
    use: "Outer cartons",
    sample: "15400141288763",
    w: 100,
    h: 32,
    hint: "13 or 14 digits. The check digit is added for you.",
  },
  ean8: {
    name: "EAN-8",
    use: "Small products in shops",
    sample: "96385074",
    w: 28,
    h: 18,
    hint: "7 or 8 digits. The check digit is added for you.",
  },
  upce: {
    name: "UPC-E",
    use: "Small products, USA and Canada",
    sample: "01234565",
    w: 24,
    h: 18,
    hint: "6 to 8 digits, starting with 0 or 1.",
  },
  itf: {
    name: "Interleaved 2 of 5",
    use: "Digits only, older warehouses",
    sample: "12345678",
    w: 40,
    h: 14,
    hint: "Digits only. An odd count gets a zero in front.",
  },
  code39: {
    name: "Code 39",
    use: "Older scanners and badges",
    sample: "TAG-42",
    w: 52,
    h: 14,
    hint: "Capital letters, numbers and - . $ / + %",
  },
};
export const square = (o: Obj) => o.type === "barcode" && ["qr", "datamatrix", "gs1datamatrix"].includes(o.symbology);

export const nameOf = (o: Obj): string => {
  if (o.name) return o.name;
  if (o.type === "text") return o.text.replace(/\*\*/g, "").replace(/\s+/g, " ").trim() || "Empty text";
  if (o.type === "barcode") return SYMBOLOGIES[o.symbology].name;
  if (o.type === "shape") return FIGURES[o.shape];
  if (o.type === "symbol") {
    const all = queries.getQueryData<SymbolGroup[]>(["symbols"])?.flatMap((g) => g.items);
    return all?.find((s) => s.id === o.symbol)?.name ?? "Symbol";
  }
  return "Picture";
};
