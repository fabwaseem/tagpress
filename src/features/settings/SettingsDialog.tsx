// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import clsx from "clsx";
import { useState } from "react";
import { again, usePrinters } from "@/app/query";
import { closeDialog, type DialogState, fail, openDialog, say, setting, useApp, useUnits } from "@/app/store";
import { Button, Choice, Segments, Toggle } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { ipc } from "@/lib/ipc";
import { open, save } from "@/lib/pick";
import { plural } from "../library/actions";
import { newPrinter } from "../print/PrintScreen";
import { tableChanged } from "../records/RecordsScreen";

type Part = NonNullable<Extract<DialogState, { kind: "settings" }>["at"]> | "printers";
const PARTS: [Part, string][] = [
  ["look", "Look and units"],
  ["printers", "Printers"],
  ["data", "Your data"],
  ["about", "About"],
];

export function SettingsDialog({ at }: { at?: Part }) {
  const [part, setPart] = useState<Part>(at === "sizes" ? "look" : (at ?? "look"));
  const s = useApp((x) => x.settings);
  const boot = useApp((x) => x.boot);
  const u = useUnits();
  const printers = usePrinters().data;
  const on = (k: string, normal: boolean) => (s[k] === undefined ? normal : s[k] === "on");
  const backup = async () => {
    const path = await save({
      title: "Save a backup",
      defaultPath: "Tagpress backup.json",
      filters: [{ name: "Tagpress backup", extensions: ["json"] }],
    });
    if (path)
      ipc
        .exportData(path)
        .then(
          () => say({ tone: "ok", title: "Saved a backup.", body: "Labels, tables, counters, sizes, printers and pictures are in it." }),
          fail,
        );
  };
  const restore = async () => {
    const path = await open({ title: "Open a backup", filters: [{ name: "Tagpress backup", extensions: ["json"] }] });
    if (typeof path !== "string") return;
    ipc.restoreData(path).then((r) => {
      for (const k of ["designs", "stocks", "printers", "counters", "assets"]) again(k);
      tableChanged();
      closeDialog();
      say({
        tone: "ok",
        title:
          r.designs || r.tables ? `Brought back ${plural(r.designs, "label")} and ${plural(r.tables, "table")}.` : "Nothing was missing.",
        body: "What was already here stayed as it is.",
      });
    }, fail);
  };
  return (
    <Dialog flush title="Settings" width={720} height={500} onClose={closeDialog}>
      <nav aria-label="Settings" className="flex w-44 shrink-0 flex-col gap-0.5 border-r border-line p-2">
        {PARTS.map(([k, l]) => (
          <button
            key={k}
            type="button"
            aria-current={k === part}
            onClick={() => setPart(k)}
            className={clsx("h-[30px] rounded px-2.5 text-left", k === part ? "bg-tape text-on-tape" : "hover:bg-hover")}
          >
            {l}
          </button>
        ))}
      </nav>
      <div className="flex min-w-0 flex-1 flex-col gap-4 overflow-auto p-5">
        {part === "look" && (
          <>
            <div className="flex items-center justify-between gap-4">
              <span>Appearance</span>
              <Segments
                label="Appearance"
                value={(s.theme as "light") ?? "system"}
                options={[
                  { value: "system", label: "As Windows" },
                  { value: "light", label: "Light" },
                  { value: "dark", label: "Dark" },
                ]}
                onValue={(v: string) => setting("theme", v)}
              />
            </div>
            <div className="flex items-center justify-between gap-4">
              <span>Units</span>
              <Segments
                label="Units"
                value={u}
                options={[
                  { value: "mm", label: "Millimetres" },
                  { value: "in", label: "Inches" },
                ]}
                onValue={(v) => setting("units", v)}
              />
            </div>
            <div className="flex items-center justify-between gap-4">
              <span>Sharpness of saved PNG pictures</span>
              <div className="w-32">
                <Choice
                  bare
                  label="Sharpness of saved PNG pictures"
                  value={s.pngDpi ?? "300"}
                  options={["150", "300", "600"].map((v) => ({ value: v, label: `${v} dpi` }))}
                  onValue={(v) => setting("pngDpi", v)}
                />
              </div>
            </div>
            <div className="flex flex-col gap-2 border-t border-line pt-4">
              <Toggle label="Rulers" value={on("rulers", true)} onValue={(v) => setting("rulers", v ? "on" : "off")} />
              <Toggle
                label="Snap to edges and middles"
                hint="Hold Ctrl while dragging to place freely."
                value={on("snap", true)}
                onValue={(v) => setting("snap", v ? "on" : "off")}
              />
              <Toggle label="Grid" value={on("grid", false)} onValue={(v) => setting("grid", v ? "on" : "off")} />
            </div>
          </>
        )}
        {part === "printers" && (
          <>
            <p className="text-ink-2">
              Every Windows printer is here by itself. Label printers on the network, and those that speak ZPL or TSPL, are added by hand.
            </p>
            <ul>
              {printers?.list.map((p) => (
                <li key={p.id} className="flex h-11 items-center gap-3 border-b border-line">
                  <span className="min-w-0 flex-1 truncate font-medium">{p.name}</span>
                  <span className="text-ink-2">
                    {p.talk === "windows" ? "Windows" : `${p.talk.toUpperCase()}${p.via.type === "network" ? `, ${p.via.host}` : ""}`}
                  </span>
                  <Button tone="quiet" onClick={() => openDialog({ kind: "printer", printer: p })}>
                    Set up
                  </Button>
                </li>
              ))}
            </ul>
            <Button className="self-start" onClick={() => openDialog({ kind: "printer", printer: newPrinter() })}>
              Add a label printer
            </Button>
          </>
        )}
        {part === "data" && (
          <>
            <p>Labels, tables, pictures and history stay on this computer, in one folder. Tagpress sends nothing anywhere.</p>
            <p className="selectable num rounded border border-line bg-field px-2.5 py-2 break-all">{boot?.dataDir}</p>
            <div className="flex flex-wrap gap-2">
              <Button onClick={() => ipc.showDataFolder().catch(fail)}>Open the folder</Button>
              <Button onClick={backup}>Save a backup</Button>
              <Button onClick={restore}>Bring back a backup</Button>
            </div>
            <p className="text-sm text-ink-2">
              A backup is one readable file. Bringing it back adds what is missing and changes nothing you already have.
            </p>
          </>
        )}
        {part === "about" && (
          <>
            <p className="stencil text-2xl">Tagpress</p>
            <p className="num">Version {boot?.version}</p>
            <p className="text-ink-2">Designs and prints labels that scan. Works without the internet.</p>
            <p className="text-ink-2">
              {boot?.updates ? "Tagpress looks for updates when it starts." : "New versions are published with the source code."}
            </p>
            <p className="text-ink-2">
              Made by Waseem Anjum.{" "}
              <button
                type="button"
                onClick={() => ipc.openWebsite(false).catch(fail)}
                className="min-h-6 text-ink underline decoration-line-2 underline-offset-2 hover:decoration-ink"
              >
                fabwaseem.com
              </button>
            </p>
            <p className="text-sm text-ink-2">
              Copyright © 2026 Waseem Anjum. Free software under AGPL-3.0, without any warranty.{" "}
              <button
                type="button"
                onClick={() => ipc.openWebsite(true).catch(fail)}
                className="min-h-6 text-ink underline decoration-line-2 underline-offset-2 hover:decoration-ink"
              >
                Source code
              </button>
            </p>
            <p className="max-w-[56ch] text-sm text-ink-2">
              Built with other open-source software. All licences are in the licences folder next to the program. EAN, UPC and GS1 numbers
              for shops must come from GS1.
            </p>
          </>
        )}
      </div>
    </Dialog>
  );
}
