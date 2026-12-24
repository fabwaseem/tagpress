// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import clsx from "clsx";
import { useState } from "react";
import { Button } from "@/components/ui/controls";
import type { Harm, Worn } from "@/lib/ipc";

export const HARMS: Record<Harm, string> = {
  spread: "Ink spread",
  faint: "Faint print",
  deadDot: "Dead dots",
  scratch: "Scratched",
  blur: "Blurred",
  curve: "Round jar",
  dirt: "Dirt",
};
const WORDS = { strong: "Strong", fair: "Fair", weak: "Weak" };
const LEVELS = ["Fails after light damage", "Survives light damage", "Survives everyday damage", "Survives heavy damage"];

/** The shop's own barcode, printed, scratched and rubbed: the last state that was tried, on a strip of liner. */
export function Wear({
  codes,
  pictures,
  name,
  many,
  busy,
  onBetter,
}: {
  codes: Worn[];
  pictures: string[][];
  name: (c: Worn) => string;
  many: boolean;
  busy: boolean;
  onBetter: (c: Worn) => void;
}) {
  const [at, setAt] = useState(0);
  const i = Math.min(at, codes.length - 1);
  const c = codes[i];
  if (!c) return null;
  return (
    <section
      aria-label="Barcode after damage"
      className={clsx("on-bar @container shrink-0 bg-bar text-on-bar transition-opacity duration-120", busy && "opacity-70")}
    >
      <div className="flex min-h-11 flex-wrap items-center gap-x-4 gap-y-1 px-4 pt-2">
        <h2 className="press text-[17px]">
          {WORDS[c.grade]} barcode, {c.passed} of {c.total}
        </h2>
        {codes.length > 1 ? (
          <div role="group" aria-label="Barcode" className="flex gap-1">
            {codes.map((x, k) => (
              <button
                key={x.object}
                type="button"
                aria-pressed={k === i}
                onClick={() => setAt(k)}
                className={clsx(
                  "rounded px-2 py-0.5",
                  k === i ? "bg-bar-2 underline decoration-tape decoration-2 underline-offset-4" : "text-on-bar-2 hover:bg-bar-2",
                )}
              >
                {name(x)}
              </button>
            ))}
          </div>
        ) : (
          <span className="truncate text-on-bar-2">{name(c)}</span>
        )}
        <span className="num text-sm text-on-bar-2">
          {many && `Weakest of all, row ${c.row}. `}
          {c.contrast < 70 && `Contrast ${c.contrast}% in red scanner light.`}
        </span>
        <span className="flex-1" />
        {c.better && (
          <Button className="h-7 border-on-bar-2! bg-transparent! hover:bg-bar-2!" title={c.better.note} onClick={() => onBetter(c)}>
            Make it stronger, {c.better.passed} of {c.total}
          </Button>
        )}
      </div>
      <ul className="flex gap-2 px-4 pt-1.5 pb-3">
        {c.trials.map((t, k) => (
          <li key={t.harm} className="min-w-0 flex-1">
            <div className="grid h-[58px] place-items-center overflow-hidden rounded-sm bg-white">
              <img alt="" src={`http://asset.localhost/proof/${pictures[i]?.[k]}`} className="size-full object-cover" draggable={false} />
            </div>
            <p className="press mt-1.5 flex flex-col justify-between gap-x-2 text-[13px]/5 @[780px]:flex-row @[780px]:text-[14px] @[780px]:items-center">
              <span className="whitespace-nowrap">{HARMS[t.harm]}</span>
              <span role="img" aria-label={LEVELS[t.survived]} title={LEVELS[t.survived]} className="flex shrink-0 gap-[3px] py-0.5">
                {[1, 2, 3].map((n) => (
                  <span
                    key={n}
                    data-on={n <= t.survived}
                    className={clsx("h-2.5 w-[7px] border", n <= t.survived ? "border-tape bg-tape" : "border-on-bar-2")}
                  />
                ))}
              </span>
            </p>
            <p className="num hidden truncate text-xs text-on-bar-2 @[780px]:block" title={t.note}>
              {t.survived === 3 ? "Reads at" : "Fails at"} {t.note}
            </p>
          </li>
        ))}
      </ul>
    </section>
  );
}
