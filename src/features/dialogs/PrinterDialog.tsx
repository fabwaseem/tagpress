// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconRulerMeasure } from "@tabler/icons-react";
import { useState } from "react";
import { again, useDesigns, usePrinters, useStocks } from "@/app/query";
import { closeDialog, fail, say, setting, useApp, useUnits } from "@/app/store";
import { Button, Choice, LengthField, NumberField, TextField, Toggle } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { ipc, isAppError, type Printer, type Stock, type Talk } from "@/lib/ipc";
import { show, size } from "@/lib/units";
import { Section } from "../designer/Inspector";
import { outputFor } from "../library/actions";

export function PrinterDialog({ printer }: { printer: Printer }) {
  const [p, setP] = useState(printer);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const u = useUnits();
  const queues = usePrinters().data?.queues ?? [];
  const settings = useApp((s) => s.settings);
  const designs = useDesigns().data ?? [];
  const shelves = useStocks().data ?? [];
  const auto = p.id.startsWith("queue:");
  const set = (q: Partial<Printer>) => {
    setError("");
    setP({ ...p, ...q });
  };
  const thermal = (q: Partial<Printer["thermal"]>) => set({ thermal: { ...p.thermal, ...q } });
  const say2 = (e: unknown) => (isAppError(e) ? setError(`${e.message} ${e.hint}`) : fail(e));

  // The test page uses the label in hand, or any other size.
  const inHand = designs.find((d) => d.design.id === settings.design)?.design.stock ?? designs[0]?.design.stock;
  const all = shelves.flatMap((s) => s.items).filter((s) => p.talk === "windows" || s.media.type === "roll");
  const [stockId, setStockId] = useState<string | null>(null);
  const fits = (s?: Stock) => s && (p.talk === "windows" || s.media.type === "roll");
  const stock = all.find((s) => s.id === stockId) ?? (fits(inHand) ? inHand : all[0]);
  const [measured, setMeasured] = useState<{ across: number; down: number; want: [number, number] } | null>(null);
  const [off, setOff] = useState({ x: 0, y: 0 });

  const test = async () => {
    if (!stock) return;
    const out = await outputFor(p, "Test print");
    if (!out) return;
    setBusy(true);
    try {
      const want = await ipc.printTest(p, stock, out.path ?? null);
      setMeasured({ across: want[0], down: want[1], want });
      setOff({ x: 0, y: 0 });
    } catch (e) {
      say2(e);
    }
    setBusy(false);
  };
  const apply = () => {
    if (!measured) return;
    const round = (n: number) => Math.round(n * 1000) / 1000;
    set({
      sx: round((p.sx * measured.want[0]) / measured.across),
      sy: round((p.sy * measured.want[1]) / measured.down),
      dx: round(p.dx - off.x),
      dy: round(p.dy - off.y),
    });
    setMeasured(null);
  };
  const keep = async () => {
    try {
      const s = await ipc.savePrinter(p);
      again("printers");
      setting("printer", s.id);
      closeDialog();
      say({ tone: "ok", title: `Saved ${s.name}.` });
    } catch (e) {
      say2(e);
    }
  };
  const via = p.via;
  return (
    <Dialog
      flush
      title={p.id ? p.name : "Add a label printer"}
      width={820}
      height={620}
      onClose={closeDialog}
      footer={
        <>
          {error ? <p className="mr-auto max-w-[64ch] text-stop">{error}</p> : <span className="mr-auto" />}
          {p.id && !auto && (
            <Button
              tone="danger"
              onClick={() =>
                ipc.deletePrinter(p.id).then(() => {
                  again("printers");
                  closeDialog();
                  say({
                    tone: "info",
                    title: `Removed ${p.name}.`,
                    action: { label: "Undo", run: () => ipc.savePrinter(p).then(() => again("printers"), fail) },
                  });
                }, fail)
              }
            >
              Remove printer
            </Button>
          )}
          <Button onClick={closeDialog}>Cancel</Button>
          <Button tone="main" onClick={keep}>
            Save printer
          </Button>
        </>
      }
    >
      <div className="w-1/2 overflow-auto border-r border-line">
        <Section title="Connection">
          {!auto && <TextField label="Name" value={p.name} onValue={(name) => set({ name })} />}
          {!auto && (
            <Choice
              label="Connected by"
              value={via.type}
              options={[
                { value: "network", label: "Network cable or Wi-Fi" },
                { value: "queue", label: "USB, through its Windows printer" },
                { value: "file", label: "Nothing, save the code to a file" },
              ]}
              onValue={(t) =>
                set({
                  via:
                    t === "network"
                      ? { type: "network", host: "", port: 9100 }
                      : t === "queue"
                        ? { type: "queue", name: queues[0]?.name ?? "" }
                        : { type: "file" },
                })
              }
            />
          )}
          {via.type === "network" && (
            <div className="grid grid-cols-[1fr_84px] gap-2">
              <TextField
                label="Address"
                placeholder="192.168.1.40"
                value={via.host}
                onValue={(host) => set({ via: { ...via, host: host.trim() } })}
              />
              <NumberField
                label="Port"
                value={via.port}
                min={1}
                max={65535}
                places={0}
                onValue={(port) => set({ via: { ...via, port: Math.round(port) } })}
              />
            </div>
          )}
          {via.type === "queue" && !auto && (
            <Choice
              label="Windows printer"
              value={via.name}
              options={queues.map((q) => ({ value: q.name, label: q.name }))}
              onValue={(name) => set({ via: { type: "queue", name } })}
            />
          )}
          <Choice<Talk>
            label="Language"
            value={p.talk}
            options={[
              ...(via.type === "queue" ? [{ value: "windows" as const, label: "Its own Windows driver", note: "any printer" }] : []),
              { value: "zpl", label: "ZPL", note: "Zebra and compatible" },
              { value: "tspl", label: "TSPL", note: "TSC and compatible" },
            ]}
            onValue={(talk) => set({ talk, mono: talk === "windows" ? p.mono : true })}
          />
          {auto && p.talk !== "windows" && (
            <p className="text-sm text-ink-2">
              Only choose this if the printer really speaks {p.talk.toUpperCase()}. Other printers would print pages of code.
            </p>
          )}
          {p.talk !== "windows" ? (
            <Choice
              label="Sharpness"
              value={String(p.dpi)}
              options={["203", "300", "600"].map((v) => ({ value: v, label: `${v} dpi` }))}
              onValue={(v) => set({ dpi: Number(v) })}
            />
          ) : (
            <Toggle
              label="Prints black only"
              hint="On for thermal printers, off for colour ones."
              value={p.mono}
              onValue={(mono) => set({ mono })}
            />
          )}
        </Section>
        {p.talk !== "windows" && (
          <Section title="Thermal printing">
            <div className="grid grid-cols-2 gap-2">
              <Choice
                label="Darkness"
                value={p.thermal.darkness === null ? "-" : String(p.thermal.darkness)}
                options={[
                  { value: "-", label: "As set on the printer" },
                  ...(p.talk === "zpl" ? [-10, -5, 0, 5, 10, 15] : [2, 4, 6, 8, 10, 12, 15]).map((n) => ({
                    value: String(n),
                    label: p.talk === "zpl" && n > 0 ? `+${n}` : String(n),
                  })),
                ]}
                onValue={(v) => thermal({ darkness: v === "-" ? null : Number(v) })}
              />
              <Choice
                label="Speed"
                value={p.thermal.speed === null ? "-" : String(p.thermal.speed)}
                options={[
                  { value: "-", label: "As set on the printer" },
                  ...[2, 3, 4, 6, 8].map((n) => ({ value: String(n), label: `${n} in a second` })),
                ]}
                onValue={(v) => thermal({ speed: v === "-" ? null : Number(v) })}
              />
              <Choice
                label="After each label"
                value={p.thermal.after}
                options={[
                  { value: "tear", label: "Stop at the tear edge" },
                  { value: "peel", label: "Peel, wait until taken" },
                  { value: "cut", label: "Cut" },
                ]}
                onValue={(after) => thermal({ after })}
              />
            </div>
            <Toggle label="Print upside down" value={p.thermal.flip} onValue={(flip) => thermal({ flip })} />
            <Toggle
              label="Let the printer draw simple barcodes"
              hint="Smaller jobs and the crispest bars. Turn off if a barcode looks wrong."
              value={p.thermal.native}
              onValue={(native) => thermal({ native })}
            />
          </Section>
        )}
      </div>
      <div className="w-1/2 overflow-auto">
        <Section title="Line it up">
          <p className="text-ink-2">Print a test, measure it with a ruler, and type what you read. Tagpress corrects the rest.</p>
          <Choice
            label="Test on"
            value={stock?.id ?? null}
            options={[...(inHand && fits(inHand) && !all.some((s) => s.id === inHand.id) ? [inHand] : []), ...all].map((s) => ({
              value: s.id,
              label: `${s.vendor} ${s.code || s.name}`,
              note: size(s.w, s.h, u),
            }))}
            onValue={setStockId}
          />
          <Button icon={IconRulerMeasure} busy={busy} disabled={!stock} onClick={test}>
            Print a test
          </Button>
          {measured && (
            <div className="flex flex-col gap-3 rounded border border-line-2 bg-field p-3">
              <p>
                The long line should be {show(measured.want[0], u)} {u}, the tall one {show(measured.want[1], u)} {u}. What does your ruler
                say?
              </p>
              <div className="grid grid-cols-2 gap-2">
                <LengthField
                  label="Long line"
                  value={measured.across}
                  min={measured.want[0] * 0.9}
                  max={measured.want[0] * 1.1}
                  step={0.1}
                  onValue={(across) => setMeasured({ ...measured, across })}
                />
                <LengthField
                  label="Tall line"
                  value={measured.down}
                  min={measured.want[1] * 0.9}
                  max={measured.want[1] * 1.1}
                  step={0.1}
                  onValue={(down) => setMeasured({ ...measured, down })}
                />
                <LengthField label="Too far right by" value={off.x} min={-20} max={20} step={0.1} onValue={(x) => setOff({ ...off, x })} />
                <LengthField label="Too far down by" value={off.y} min={-20} max={20} step={0.1} onValue={(y) => setOff({ ...off, y })} />
              </div>
              <Button tone="main" onClick={apply}>
                Correct it
              </Button>
            </div>
          )}
        </Section>
        <Section
          title="Correction in use"
          action={
            <Button
              tone="quiet"
              className="h-6 px-2"
              disabled={p.dx === 0 && p.dy === 0 && p.sx === 100 && p.sy === 100}
              onClick={() => set({ dx: 0, dy: 0, sx: 100, sy: 100 })}
            >
              Reset
            </Button>
          }
        >
          <div className="grid grid-cols-2 gap-2">
            <LengthField label="Move right" value={p.dx} min={-50} max={50} step={0.1} onValue={(dx) => set({ dx })} />
            <LengthField label="Move down" value={p.dy} min={-50} max={50} step={0.1} onValue={(dy) => set({ dy })} />
            <NumberField label="Width" unit="%" places={3} value={p.sx} min={90} max={110} step={0.1} onValue={(sx) => set({ sx })} />
            <NumberField label="Height" unit="%" places={3} value={p.sy} min={90} max={110} step={0.1} onValue={(sy) => set({ sy })} />
          </div>
          <p className="text-sm text-ink-2">Used for this printer only, on every label.</p>
        </Section>
      </div>
    </Dialog>
  );
}
