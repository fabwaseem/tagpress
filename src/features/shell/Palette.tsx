// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconSearch } from "@tabler/icons-react";
import clsx from "clsx";
import { useMemo, useRef, useState } from "react";
import { useApp } from "@/app/store";
import { Dialog } from "@/components/ui/overlays";
import { type Command, commands } from "./commands";

function rank(c: Command, words: string[]): number {
  const t = c.label.toLowerCase();
  if (!words.every((w) => t.includes(w))) return -1;
  const first = words[0] ?? "";
  return t.startsWith(first) ? 2 : t.includes(` ${first}`) ? 1 : 0;
}
export function Palette() {
  const [text, setText] = useState("");
  const [at, setAt] = useState(0);
  const all = useMemo(commands, []);
  const list = useRef<HTMLDivElement>(null);
  const words = text.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const shown = words.length
    ? all
        .map((c) => ({ c, r: rank(c, words) }))
        .filter((x) => x.r >= 0)
        .sort((a, b) => b.r - a.r)
        .map((x) => x.c)
        .slice(0, 40)
    : all.slice(0, 60);
  const close = () => useApp.setState({ palette: false });
  const run = (c?: Command) => {
    if (!c) return;
    close();
    // Once the palette has gone, so that focus goes to the right place.
    setTimeout(c.run, 0);
  };
  const to = (n: number) => {
    setAt(n);
    list.current?.querySelector(`[data-n="${n}"]`)?.scrollIntoView({ block: "nearest" });
  };
  return (
    <Dialog bare title="Find any command" width={560} onClose={close}>
      <div className="flex items-center gap-2 border-b border-line px-3">
        <IconSearch size={18} className="text-ink-2" />
        <input
          data-autofocus
          role="combobox"
          aria-expanded
          aria-controls="commands"
          aria-activedescendant={shown[at] ? `cmd-${shown[at]?.id}` : undefined}
          aria-label="Find any command"
          placeholder="Find a command, a label or a table"
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            to(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              to((at + (e.key === "ArrowDown" ? 1 : -1) + shown.length) % Math.max(1, shown.length));
            } else if (e.key === "Enter") run(shown[at]);
          }}
          className="h-11 flex-1 bg-transparent text-lg outline-none"
        />
      </div>
      <div ref={list} id="commands" role="listbox" aria-label="Commands" className="max-h-[52vh] overflow-auto p-1.5">
        {!shown.length && <p className="p-3 text-ink-2">Nothing called “{text}”.</p>}
        {shown.map((c, i) => (
          <div key={c.id}>
            {c.group !== shown[i - 1]?.group && !words.length && <div className="press px-2 pt-2 pb-1 text-sm text-ink-2">{c.group}</div>}
            <button
              type="button"
              role="option"
              id={`cmd-${c.id}`}
              data-n={i}
              tabIndex={-1}
              aria-selected={i === at}
              onMouseMove={() => setAt(i)}
              onClick={() => run(c)}
              className={clsx("flex h-8 w-full items-center gap-2.5 rounded px-2 text-left", i === at && "bg-tape text-on-tape")}
            >
              <c.icon size={17} stroke={1.75} />
              <span className="flex-1 truncate">{c.label}</span>
              {words.length > 0 && <span className={clsx("text-sm", i !== at && "text-ink-2")}>{c.group}</span>}
              {c.keys && <span className={clsx("num text-sm", i !== at && "text-ink-2")}>{c.keys}</span>}
            </button>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
