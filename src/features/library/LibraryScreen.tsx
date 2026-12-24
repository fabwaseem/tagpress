// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconDots, IconFolderOpen, IconPlus, IconSearch } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useDeferredValue, useState } from "react";
import { again, useDesigns, useStarters } from "@/app/query";
import { fail, openDialog, useUnits } from "@/app/store";
import { fitted, LabelView } from "@/components/LabelView";
import { Button, Choice, fieldClass } from "@/components/ui/controls";
import { Context, type Entry, Menu } from "@/components/ui/overlays";
import { type Design, ipc, type Label, type Saved, type Starter } from "@/lib/ipc";
import { size } from "@/lib/units";
import { openDesign } from "../designer/editor";
import { deleteDesign, duplicateDesign, newLabel, openFile, openPrint, takeStarter } from "./actions";

const ago = (t: number) => {
  const s = Date.now() / 1000 - t;
  if (s < 90) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} h ago`;
  return new Date(t * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
};
type Order = "recent" | "name" | "size";

export function LibraryScreen() {
  const { data, isPending, error, refetch } = useDesigns();
  const starters = useStarters();
  const [find, setFind] = useState("");
  const [order, setOrder] = useState<Order>("recent");
  const words = useDeferredValue(find.trim().toLowerCase());
  const all = data ?? [];
  const list = all
    .filter((d) => !words || `${d.design.name} ${d.design.stock.vendor} ${d.design.stock.code}`.toLowerCase().includes(words))
    .sort((a, b) =>
      order === "name"
        ? a.design.name.localeCompare(b.design.name)
        : order === "size"
          ? b.design.stock.w * b.design.stock.h - a.design.stock.w * a.design.stock.h
          : 0,
    );
  const thumbs = useQuery({
    queryKey: ["thumbs", all.map((d) => `${d.design.id}${d.updated}`).join()],
    queryFn: async () => {
      const labels = await ipc.thumbs(
        all.map((d) => d.design),
        all.map(() => null),
      );
      return new Map(all.map((d, i) => [d.design.id, labels[i] as Label]));
    },
    enabled: all.length > 0,
    placeholderData: (p) => p,
  });
  if (error)
    return (
      <Center title="Your labels could not be read">
        <Button tone="main" onClick={() => refetch()}>
          Try again
        </Button>
      </Center>
    );
  return (
    <div className="bench flex min-h-0 flex-1 flex-col">
      <div className="relative min-h-0 flex-1 overflow-y-auto">
        <div className="px-8 pt-6 pb-10">
          {all.length > 0 && (
            <>
              <header className="flex flex-wrap items-center gap-2">
                <h1 className="stencil mr-auto text-2xl">Labels</h1>
                {all.length > 3 && (
                  <>
                    <div className="relative w-56">
                      <IconSearch size={16} className="pointer-events-none absolute top-[7px] left-2 text-ink-2" />
                      <input
                        aria-label="Find a label"
                        placeholder="Find a label"
                        value={find}
                        onChange={(e) => setFind(e.target.value)}
                        className={`${fieldClass} pl-8 text-ink`}
                      />
                    </div>
                    <div className="w-36">
                      <Choice
                        bare
                        label="Order"
                        value={order}
                        options={[
                          { value: "recent", label: "Last changed" },
                          { value: "name", label: "By name" },
                          { value: "size", label: "Largest first" },
                        ]}
                        onValue={setOrder}
                      />
                    </div>
                  </>
                )}
                <Button icon={IconFolderOpen} onClick={() => openFile()}>
                  Open a file
                </Button>
                <Button tone="main" icon={IconPlus} onClick={newLabel}>
                  New label
                </Button>
              </header>
              {list.length ? (
                <ul className="mt-7 flex flex-wrap items-end gap-x-9 gap-y-9">
                  {list.map((d) => (
                    <Mine key={d.design.id} d={d} label={thumbs.data?.get(d.design.id)} />
                  ))}
                </ul>
              ) : (
                <p className="mt-10">
                  No label matches “{find}”.{" "}
                  <button type="button" className="font-medium underline underline-offset-2" onClick={() => setFind("")}>
                    Show all
                  </button>
                </p>
              )}
            </>
          )}
          {!isPending && <Starters list={starters.data ?? []} first={!all.length} />}
        </div>
      </div>
    </div>
  );
}
export function Center({ title, text, children }: { title: string; text?: string; children?: React.ReactNode }) {
  return (
    <div className="grid flex-1 place-items-center p-8">
      <div className="max-w-md text-center">
        <h2 className="stencil text-xl">{title}</h2>
        {text && <p className="mt-2 text-ink-2">{text}</p>}
        {children && <div className="mt-4 flex justify-center gap-2">{children}</div>}
      </div>
    </div>
  );
}

function Thumb({ label, design, max = [230, 150] }: { label?: Label; design: Design; max?: [number, number] }) {
  // Everything lies on one bench: big labels look big, small ones small, within reason.
  const { stock } = design;
  const f = fitted(stock.w, stock.h, ...max, 2.6);
  return label ? (
    <LabelView label={label} paper={design.paper} width={f.width} title={design.name} />
  ) : (
    <div className="waiting" style={{ width: f.width, height: f.height }} />
  );
}

function Mine({ d, label }: { d: Saved; label?: Label }) {
  const u = useUnits();
  const entries = (): Entry[] => [
    { label: "Open", run: () => openDesign(d.design) },
    { label: "Print", run: () => openPrint(d.design.id) },
    "-",
    {
      label: "Rename",
      run: () => openDialog({ kind: "name", title: "Rename this label", label: "Name", value: d.design.name, yes: "Rename", run: rename }),
    },
    { label: "Duplicate", run: () => duplicateDesign(d.design) },
    "-",
    { label: "Delete", danger: true, run: () => deleteDesign(d.design) },
  ];
  const rename = (name: string) => ipc.saveDesign({ ...d.design, name }).then(() => again("designs"), fail);
  return (
    <li className="group max-w-[230px]">
      <Context items={entries}>
        <button
          type="button"
          aria-label={`Open ${d.design.name}`}
          onClick={() => openDesign(d.design)}
          className="block transition-transform duration-150 hover:-translate-y-0.5 active:translate-y-0"
        >
          <Thumb label={label} design={d.design} />
        </button>
        <div className="mt-3 flex items-start gap-1">
          <div className="min-w-0 flex-1">
            <p className="press truncate text-[16px] leading-tight">{d.design.name}</p>
            <p className="num text-sm">
              {size(d.design.stock.w, d.design.stock.h, u)} · {ago(d.updated)}
            </p>
          </div>
          <Menu items={entries} align="end">
            <button
              type="button"
              aria-label={`More for ${d.design.name}`}
              className="grid size-7 shrink-0 place-items-center rounded opacity-60 group-hover:opacity-100 hover:bg-black/10 focus-visible:opacity-100 data-popup-open:opacity-100"
            >
              <IconDots size={17} />
            </button>
          </Menu>
        </div>
      </Context>
    </li>
  );
}

function Starters({ list, first }: { list: Starter[]; first: boolean }) {
  const u = useUnits();
  const thumbs = useQuery({
    queryKey: ["starterThumbs"],
    queryFn: async () => {
      const labels = await ipc.thumbs(
        list.map((s) => s.design),
        list.map((s) => s.record),
      );
      return new Map(list.map((s, i) => [s.id, labels[i] as Label]));
    },
    enabled: list.length > 0,
  });
  return (
    <section className={first ? "" : "mt-14 border-t border-ink/25 pt-7"}>
      {first ? (
        <header className="flex flex-wrap items-end gap-x-10 gap-y-4">
          <div className="max-w-[560px]">
            <h1 className="stencil text-2xl">Pick a label to start from</h1>
            <p className="mt-2 text-lg">
              Each one comes with sample products, so you can print it right away. Change the words, or swap in your own list later.
            </p>
          </div>
          <div className="ml-auto flex gap-2">
            <Button icon={IconFolderOpen} onClick={() => openFile()}>
              Open a file
            </Button>
            <Button icon={IconPlus} onClick={newLabel}>
              Start from a blank label
            </Button>
          </div>
        </header>
      ) : (
        <h2 className="stencil text-xl">Start from a ready-made label</h2>
      )}
      <ul className="mt-8 flex flex-wrap items-end gap-x-10 gap-y-10">
        {list.map((s) => (
          <li key={s.id} className="max-w-[230px]">
            <button type="button" onClick={() => takeStarter(s.id)} className="group block text-left">
              <span aria-hidden className="block transition-transform duration-150 group-hover:-translate-y-0.5">
                <Thumb label={thumbs.data?.get(s.id)} design={s.design} />
              </span>
              <span className="block min-h-[96px] pt-3">
                <span className="press block text-[16px] leading-tight underline-offset-2 group-hover:underline">{s.design.name}</span>
                <span className="num block text-sm">{size(s.design.stock.w, s.design.stock.h, u)}</span>
                <span className="block text-sm">{s.blurb}</span>
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
