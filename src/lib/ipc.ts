// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

/** Every call into Rust, typed by hand to match `src-tauri/src/commands`. */
import { Channel, invoke } from "@tauri-apps/api/core";

export interface AppError {
  code: string;
  message: string;
  hint: string;
}
export type Rec = Record<string, string>;

export type OutlineKind = "rect" | "oval" | "tag" | "arch" | "hexagon" | "scallop";
export type Media =
  | {
      type: "sheet";
      pageW: number;
      pageH: number;
      left: number;
      top: number;
      pitchX: number;
      pitchY: number;
      cols: number;
      rows: number;
      cut?: boolean;
    }
  | { type: "roll"; gap: number; across: number; acrossGap: number; mark: "gap" | "black" | "continuous" };
export interface Stock {
  id: string;
  vendor: string;
  code: string;
  name: string;
  w: number;
  h: number;
  shape: { kind: OutlineKind; r: number; hole: number };
  media: Media;
}
export type Test = "is" | "not" | "contains" | "above" | "below" | "empty" | "filled";
export interface Rule {
  field: string;
  op: Test;
  value: string;
}
export interface When {
  all: boolean;
  rules: Rule[];
}
export type Figure = "rect" | "ellipse" | "line" | "triangle" | "hexagon" | "star" | "burst" | "arrow";
export type Symbology =
  "code128" | "gs1128" | "ean13" | "ean8" | "upca" | "upce" | "itf" | "itf14" | "code39" | "qr" | "datamatrix" | "gs1datamatrix";
export interface TextKind {
  type: "text";
  text: string;
  font: string;
  weight: number;
  italic: boolean;
  size: number;
  align: "left" | "center" | "right";
  valign: "top" | "middle" | "bottom";
  leading: number;
  tracking: number;
  fit: "wrap" | "shrink" | "line";
  color: string;
  caps: boolean;
}
export interface ShapeKind {
  type: "shape";
  shape: Figure;
  fill: string | null;
  stroke: string | null;
  strokeW: number;
  radius: number;
  dash: boolean;
}
export interface ImageKind {
  type: "image";
  asset: string;
  fit: "contain" | "cover" | "stretch";
  tone: "dots" | "solid";
  threshold: number;
}
export interface SymbolKind {
  type: "symbol";
  symbol: string;
  color: string;
  heft: number;
}
export interface BarcodeKind {
  type: "barcode";
  symbology: Symbology;
  data: string;
  human: "none" | "below" | "above";
  humanSize: number;
  font: string;
  color: string;
  ecc: "L" | "M" | "Q" | "H";
  bearer: boolean;
}
export type Kind = TextKind | ShapeKind | ImageKind | SymbolKind | BarcodeKind;
export interface Base {
  id: string;
  name: string;
  x: number;
  y: number;
  w: number;
  h: number;
  rot: number;
  locked: boolean;
  hidden: boolean;
  when: When | null;
}
export type Obj = Base & Kind;
export interface Design {
  id: string;
  name: string;
  stock: Stock;
  dpi: number;
  mono: boolean;
  paper: string;
  objects: Obj[];
  table: string | null;
  food?: Food | null;
}
export type Role = "name" | "ingredients" | "contains" | "quantity" | "date" | "maker" | "storage" | "lot" | "strength" | "nutrition";
export interface Food {
  market: "eu" | "uk" | "us";
  /** Largest side of the pack in square centimetres. */
  surface: number | null;
  small: boolean;
  direct: boolean;
  roles: Partial<Record<Role, string>>;
}
export interface Fact {
  role: Role;
  state: "here" | "elsewhere" | "unneeded" | "missing";
  object: string | null;
  text: string;
  chosen: boolean;
  needed: boolean;
}
export interface Finding {
  weight: "must" | "look";
  code: string;
  object: string | null;
  title: string;
  detail: string;
  source: { id: string; label: string } | null;
  fix: { label: string; objects: Obj[] } | null;
  count: number;
  rows: number[];
}
export type Harm = "spread" | "faint" | "deadDot" | "scratch" | "blur" | "curve" | "dirt";
export interface Worn {
  object: string;
  kind: string;
  reads: string;
  grade: "weak" | "fair" | "strong";
  passed: number;
  total: number;
  module: number;
  contrast: number;
  trials: { harm: Harm; survived: number; note: string }[];
  row: number;
  better: { object: Obj; passed: number; note: string } | null;
}
export interface Proof {
  records: number;
  looked: number;
  facts: Fact[];
  found: Finding[];
  groups: (Issue & { count: number; rows: number[] })[];
  codes: Worn[];
  changes: { row: number; name: string; added: string[]; gone: string[]; at: number }[];
  scanned: number;
  pictures: string[][];
}
export interface Saved {
  design: Design;
  created: number;
  updated: number;
}
export interface Issue {
  level: "stop" | "care";
  object: string | null;
  code: string;
  message: string;
  hint: string;
}
export type Mark =
  | { t: "fill"; d: string; c: string }
  | { t: "line"; d: string; c: string; w: number; dash: number | null }
  | { t: "pic"; src: string; m: number[]; w: number; h: number; clip: number[]; turn: number[] };
export type Box = [number, number, number, number];
export interface Piece {
  id: string;
  marks: Mark[];
  ink: Box | null;
  bar: { module: number; moduleDots: number; modules: number; quiet: Box; reads: string } | null;
  widths: [number, number] | null;
  size: number | null;
  text: string | null;
}
export interface Label {
  w: number;
  h: number;
  outline: string;
  pieces: Piece[];
  issues: Issue[];
}
export interface Starter {
  id: string;
  group: string;
  blurb: string;
  design: Design;
  record: Rec | null;
}
export interface Shelf {
  vendor: string;
  items: Stock[];
}
export interface Source {
  path: string;
  sheet: string | null;
  headers: boolean;
}
export interface Table {
  id: string;
  name: string;
  columns: string[];
  rows: number;
  source: Source | null;
  updated: number;
}
export interface Line {
  id: number;
  pos: number;
  cells: string[];
  design: string | null;
}
export type Sort = [number, boolean] | null;
export interface Sheet {
  columns: string[];
  rows: string[][];
  sheets: string[];
  notes: string[];
}
export interface Counter {
  name: string;
  next: number;
  step: number;
  width: number;
  perLabel: boolean;
}
export interface Thermal {
  native: boolean;
  darkness: number | null;
  speed: number | null;
  after: "tear" | "peel" | "cut";
  flip: boolean;
}
export type Via = { type: "queue"; name: string } | { type: "network"; host: string; port: number } | { type: "file" };
export type Talk = "windows" | "zpl" | "tspl";
export interface Printer {
  id: string;
  name: string;
  talk: Talk;
  via: Via;
  dpi: number;
  mono: boolean;
  dx: number;
  dy: number;
  sx: number;
  sy: number;
  thermal: Thermal;
}
export interface Queue {
  name: string;
  default: boolean;
  trouble: string | null;
  waiting: number;
  toFile: boolean;
}
export interface Paper {
  w: number;
  h: number;
  left: number;
  top: number;
  width: number;
  height: number;
  dpiX: number;
  dpiY: number;
}
export type Copies = { type: "same"; n: number } | { type: "column"; name: string } | { type: "each"; n: number[] };
export type Rows = { type: "none" } | { type: "all"; table: string } | { type: "some"; table: string; ids: number[] };
export interface Request {
  design: Design;
  rows: Rows;
  copies: Copies;
  printer: string;
  start: number;
  output?: string;
  /** Set labels from a roll out on ordinary paper, in mm. */
  plain?: [number, number] | null;
  skipBad: boolean;
}
export interface Report {
  labels: number;
  records: number;
  pages: number;
  checked: number;
  scanned: number;
  sampled: boolean;
  badLabels: number;
  groups: (Issue & { count: number; rows: number[] })[];
}
export interface Stretch {
  stock: Stock;
  labels: number;
  pages: number;
  items: { page: number; slot: number; row: number; label: Label }[];
}
export interface Progress {
  done: number;
  total: number;
  note: string;
}
export interface Printed {
  job: number;
  labels: number;
  pages: number;
  skipped: number;
  output: string | null;
}
export interface Trace {
  hits: { job: number; at: number; design: string; printer: string; row: number; name: string; labels: number; text: string }[];
  jobs: number;
  labels: number;
  /** Older prints were not reached in time. */
  cut: boolean;
}
export interface Job {
  id: number;
  at: number;
  name: string;
  printer: string;
  labels: number;
  records: number;
  status: "done" | "stopped" | "failed";
  note: string;
}
export interface Kept {
  design: Design;
  records: Rec[];
  copies: Copies;
  counters: Counter[];
  printer: string;
  start: number;
  when: string;
}
export interface Boot {
  version: string;
  settings: Record<string, string>;
  dataDir: string;
  updates: boolean;
  files: string[];
}
export interface Family {
  name: string;
  weights: number[];
  italic: boolean;
  builtIn: boolean;
}
export interface Asset {
  id: string;
  name: string;
  w: number;
  h: number;
}
export interface SymbolGroup {
  name: string;
  items: { id: string; name: string; d: string[] }[];
}
export interface Ask {
  design: Design;
  ids?: number[];
  records?: Rec[];
  first?: number;
  total?: number;
}

function channel(tick?: (p: Progress) => void) {
  const c = new Channel<Progress>();
  if (tick) c.onmessage = tick;
  return c;
}
type Tick = (p: Progress) => void;

export const ipc = {
  boot: () => invoke<Boot>("boot"),
  fonts: () => invoke<Family[]>("fonts"),
  set: (key: string, value: string) => invoke<void>("setting_set", { key, value }),
  exportData: (path: string) => invoke<void>("export_data", { path }),
  restoreData: (path: string) => invoke<{ designs: number; tables: number }>("restore_data", { path }),
  showDataFolder: () => invoke<void>("show_data_folder"),
  showInFolder: (path: string) => invoke<void>("show_in_folder", { path }),
  openQuick: () => invoke<void>("open_quick"),
  openMain: () => invoke<void>("open_main"),

  render: (ask: Ask) => invoke<Label[]>("render", { ask }),
  thumbs: (designs: Design[], records: (Rec | null)[]) => invoke<Label[]>("thumbs", { designs, records }),
  symbols: () => invoke<SymbolGroup[]>("symbol_library"),
  outline: (stock: Stock) => invoke<string>("outline", { stock }),

  designs: () => invoke<Saved[]>("designs"),
  saveDesign: (design: Design) => invoke<Design>("design_save", { design }),
  deleteDesign: (id: string) => invoke<void>("design_delete", { id }),
  restoreDesign: (id: string) => invoke<void>("design_restore", { id }),
  exportDesign: (design: Design, path: string) => invoke<void>("design_export", { design, path }),
  importDesign: (path: string) => invoke<Design>("design_import", { path }),
  starters: () => invoke<Starter[]>("starters_list"),
  takeStarter: (id: string) => invoke<Design>("starter_use", { id }),
  stocks: () => invoke<Shelf[]>("stocks"),
  saveStock: (stock: Stock) => invoke<Stock>("stock_save", { stock }),
  deleteStock: (id: string) => invoke<void>("stock_delete", { id }),
  assets: () => invoke<Asset[]>("assets"),
  addAsset: (path: string) => invoke<Asset>("asset_add", { path }),
  pasteAsset: (bytes: Uint8Array) => invoke<Asset>("asset_paste", bytes),

  tables: () => invoke<Table[]>("tables"),
  lines: (table: string, find: string, sort: Sort, offset: number, limit: number) =>
    invoke<{ total: number; lines: Line[] }>("lines", { table, find, sort, offset, limit }),
  lineIds: (table: string, find: string, sort: Sort) => invoke<number[]>("line_ids", { table, find, sort }),
  someLines: (ids: number[]) => invoke<Line[]>("some_lines", { ids }),
  lookAtTable: (path: string, sheet: string | null, headers: boolean) =>
    invoke<Sheet & { total: number }>("table_look", { path, sheet, headers }),
  importTable: (path: string, sheet: string | null, headers: boolean, title: string) =>
    invoke<Table>("table_import", { path, sheet, headers, title }),
  refreshTable: (id: string) => invoke<Table>("table_refresh", { id }),
  newTable: (title: string, columns: string[], rows: string[][]) => invoke<Table>("table_new", { title, columns, rows }),
  cellsFromText: (text: string, headers: boolean) => invoke<Sheet>("cells_from_text", { text, headers }),
  renameTable: (id: string, title: string) => invoke<void>("table_rename", { id, title }),
  deleteTable: (id: string) => invoke<void>("table_delete", { id }),
  restoreTable: (id: string) => invoke<void>("table_restore", { id }),
  setColumns: (id: string, names: string[], from: (number | null)[]) => invoke<Table>("table_columns", { id, names, from }),
  setCell: (row: number, col: number, value: string) => invoke<void>("cell_set", { row, col, value }),
  addLines: (table: string, lines: Partial<Line>[]) => invoke<number[]>("lines_add", { table, lines }),
  deleteLines: (ids: number[]) => invoke<Line[]>("lines_delete", { ids }),
  setLineDesign: (ids: number[], design: string | null) => invoke<void>("lines_design", { ids, design }),
  columnValues: (table: string, field: string) => invoke<string[]>("column_values", { table, field }),
  exportTable: (id: string, path: string) => invoke<void>("table_export", { id, path }),
  counters: () => invoke<Counter[]>("counters"),
  saveCounter: (old: string | null, counter: Counter) => invoke<void>("counter_save", { old, counter }),
  deleteCounter: (title: string) => invoke<void>("counter_delete", { title }),

  proof: (request: Request, at: number, one: boolean, wear: boolean, job: number, tick?: Tick) =>
    invoke<Proof>("proof_labels", { request, at, one, wear, job, progress: channel(tick) }),
  proofSheet: (request: Request, at: number, path: string, job: number, tick?: Tick) =>
    invoke<void>("proof_sheet", { request, at, path, job, progress: channel(tick) }),
  readPhoto: (path: string, request: Request) => invoke<{ kind: string; text: string; rows: number[] }[]>("read_photo", { path, request }),
  openWebsite: (source: boolean) => invoke<void>("open_website", { source }),
  openSource: (id: string) => invoke<void>("open_source", { id }),

  printers: () => invoke<{ list: Printer[]; queues: Queue[] }>("printers"),
  savePrinter: (printer: Printer) => invoke<Printer>("printer_save", { printer }),
  deletePrinter: (id: string) => invoke<void>("printer_delete", { id }),
  paper: (id: string, stock: Stock) => invoke<Paper | null>("paper", { id, stock }),
  stop: (job: number) => invoke<void>("stop_job", { job }),
  check: (request: Request, job: number, tick?: Tick) => invoke<Report>("check_job", { request, job, progress: channel(tick) }),
  stretch: (request: Request, from: number, count: number) => invoke<Stretch>("stretch", { request, from, count }),
  print: (request: Request, job: number, tick?: Tick) => invoke<Printed>("print_job", { request, job, progress: channel(tick) }),
  printTest: (printer: Printer, stock: Stock, outputPath: string | null) =>
    invoke<[number, number]>("print_test", { printer, stock, outputPath }),
  exportPdf: (request: Request, path: string, job: number, tick?: Tick) =>
    invoke<Printed>("export_pdf", { request, path, job, progress: channel(tick) }),
  exportPng: (request: Request, path: string, dpi: number, job: number, tick?: Tick) =>
    invoke<Printed>("export_png", { request, path, dpi, job, progress: channel(tick) }),
  history: () => invoke<Job[]>("history"),
  findPrinted: (find: string) => invoke<Trace>("history_find", { find }),
  saveFound: (find: string, path: string) => invoke<number>("history_find_save", { find, path }),
  historyJob: (id: number) => invoke<Kept>("history_job", { id }),
  clearHistory: () => invoke<void>("history_clear"),
  reprint: (id: number, printerId: string, outputPath: string | null, job: number, tick?: Tick) =>
    invoke<Printed>("reprint", { id, printerId, outputPath, job, progress: channel(tick) }),
  code: (request: Request, talk: Talk) => invoke<string>("code_of", { request, talk }),
};

export const isAppError = (e: unknown): e is AppError => typeof e === "object" && e !== null && "message" in e && "hint" in e;
