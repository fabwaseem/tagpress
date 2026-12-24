// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconChevronLeft, IconChevronRight, IconPlayerSkipBack, IconPlayerSkipForward } from "@tabler/icons-react";
import { keepPreviousData, useQueries } from "@tanstack/react-query";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTables } from "@/app/query";
import { go } from "@/app/store";
import { fitted, LabelView } from "@/components/LabelView";
import { Roll } from "@/components/Roll";
import { Button, IconButton, NumberField } from "@/components/ui/controls";
import type { Design, Label } from "@/lib/ipc";
import { ipc } from "@/lib/ipc";
import { setTable, step, useEditor } from "./editor";

const CHUNK = 8;
const HEIGHT = 84;
let revs = 0;
const revOf = new WeakMap<Design, number>();
const rev = (d: Design) => {
  let r = revOf.get(d);
  if (!r) {
    r = ++revs;
    revOf.set(d, r);
  }
  return r;
};

/** The roll of labels under the design. Stepping peels the finished one off its liner. */
export function RollStrip() {
  const { ids, at } = useEditor();
  const drawn = useEditor((s) => s.drawn);
  const tables = useTables().data;
  const [design, setDesign] = useState(drawn);
  const web = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(600);
  useEffect(() => {
    // The strip follows a moment behind, so that dragging stays smooth.
    const t = setTimeout(() => setDesign(drawn), design?.id === drawn?.id ? 300 : 0);
    return () => clearTimeout(t);
  }, [drawn, design?.id]);
  useLayoutEffect(() => {
    const el = web.current;
    if (!el) return;
    const o = new ResizeObserver(() => setWidth(el.clientWidth));
    o.observe(el);
    return () => o.disconnect();
  }, []);

  const same = !ids.length;
  const total = same ? 200 : ids.length;
  const f = design ? fitted(design.stock.w, design.stock.h, 190, HEIGHT - 16) : { width: 100, height: 60, k: 1 };
  const pitch = f.width + 14;
  const seen = Math.ceil(width / pitch) + 1;
  const [from, to] = [Math.floor(Math.max(0, at - 1) / CHUNK), Math.floor(Math.min(total - 1, at + seen) / CHUNK)];
  const chunks = Array.from({ length: Math.max(1, to - from + 1) }, (_, i) => from + i);
  const got = useQueries({
    queries: chunks.map((c) => {
      const part = ids.slice(c * CHUNK, (c + 1) * CHUNK);
      return {
        queryKey: ["strip", design?.id, c, design ? rev(design) : 0, part.join()],
        queryFn: () =>
          ipc.render({
            design: design as Design,
            ids: part,
            records: same ? Array(CHUNK).fill({}) : [],
            first: c * CHUNK + 1,
            total: Math.max(1, ids.length),
          }),
        enabled: !!design,
        gcTime: 15_000,
        placeholderData: keepPreviousData,
      };
    }),
  });
  const labels = new Map<number, Label>();
  got.forEach((q, i) => {
    q.data?.forEach((l, k) => void labels.set((chunks[i] as number) * CHUNK + k, l));
  });

  const first = tables?.[0];
  return (
    <div className="on-bar flex h-[100px] shrink-0 items-stretch bg-bar text-on-bar" data-strip>
      <div className="flex w-[172px] shrink-0 flex-col justify-center gap-1.5 border-r border-bar-2 px-3">
        {same ? (
          <>
            <p className="text-sm text-on-bar-2">{design?.table ? "This table has no rows yet." : "The same label every time."}</p>
            <Button
              className="h-7 w-full overflow-hidden border-on-bar-2/50 bg-transparent hover:bg-bar-2 active:bg-bar-2"
              onClick={() => (!design?.table && first ? setTable(first.id) : go("records"))}
            >
              {design?.table ? "Add rows" : first ? "Use a table" : "Add a table"}
            </Button>
          </>
        ) : (
          <>
            <div className="flex items-center gap-2">
              <NumberField
                bare
                label="Record"
                value={at + 1}
                min={1}
                max={ids.length}
                places={0}
                onValue={(n) => step(0, Math.round(n) - 1)}
                className="press h-7! w-16! border-on-bar-2/60! bg-bar-2! text-[17px]/6 text-on-bar hover:border-on-bar! focus:border-tape! focus:outline-tape!"
              />
              <span className="press num text-[17px]/6 whitespace-nowrap text-on-bar-2">of {ids.length}</span>
            </div>
            <div className="-ml-1.5 flex items-center">
              {(
                [
                  [IconPlayerSkipBack, "First record", "", () => step(0, 0), at === 0],
                  [IconChevronLeft, "Previous record", "Page Up", () => step(-1), at === 0],
                  [IconChevronRight, "Next record", "Page Down", () => step(1), at >= ids.length - 1],
                  [IconPlayerSkipForward, "Last record", "", () => step(0, ids.length - 1), at >= ids.length - 1],
                ] as const
              ).map(([icon, label, keys, run, off]) => (
                <IconButton
                  key={label}
                  icon={icon}
                  label={label}
                  keys={keys}
                  side="top"
                  size={28}
                  disabled={off}
                  onClick={run}
                  className="hover:bg-bar-2 active:bg-bar-2"
                />
              ))}
            </div>
          </>
        )}
      </div>
      <div ref={web} className="relative min-w-0 flex-1 overflow-hidden">
        {design && (
          <Roll
            at={at}
            total={total}
            pitch={pitch}
            width={width}
            height={HEIGHT}
            label={(i) => {
              const l = labels.get(i);
              return l ? (
                <LabelView flat label={l} paper={design.paper} width={f.width} title={`Record ${i + 1}`} />
              ) : (
                <div className="waiting rounded-sm opacity-30" style={{ width: f.width, height: f.height }} />
              );
            }}
            onPick={same ? undefined : (i) => step(0, i)}
          />
        )}
      </div>
    </div>
  );
}
