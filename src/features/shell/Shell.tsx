// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import {
  IconAlertCircle,
  IconBolt,
  IconCircleCheck,
  IconCopy,
  IconInfoCircle,
  IconMinus,
  IconSearch,
  IconSettings,
  IconSquare,
  IconX,
} from "@tabler/icons-react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import clsx from "clsx";
import { useEffect, useState } from "react";
import { fail, go, hush, openDialog, type Screen, stopJob, useApp } from "@/app/store";
import { Button, Tip } from "@/components/ui/controls";
import { ipc } from "@/lib/ipc";
import { openPrint } from "../library/actions";

const TABS: [Screen, string][] = [
  ["labels", "Labels"],
  ["records", "Records"],
  ["check", "Check"],
  ["print", "Print"],
  ["history", "History"],
];
const win = getCurrentWindow();

/** Minimise, maximise and close, drawn by us. The middle one is also known to Windows, for its snap layouts. */
export function WindowButtons({ small }: { small?: boolean }) {
  const [max, setMax] = useState(false);
  const [hot, setHot] = useState(false);
  useEffect(() => {
    const read = () => win.isMaximized().then(setMax);
    read();
    const a = win.onResized(read);
    const b = listen<boolean>("maximise-hover", (e) => setHot(e.payload));
    return () => {
      a.then((f) => f());
      b.then((f) => f());
    };
  }, []);
  const c = "grid h-[38px] w-[44px] place-items-center transition-colors duration-100";
  return (
    <div className="flex shrink-0">
      <button type="button" aria-label="Minimise" onClick={() => win.minimize()} className={clsx(c, "hover:bg-bar-2")}>
        <IconMinus size={16} />
      </button>
      {!small && (
        <button
          type="button"
          aria-label={max ? "Restore" : "Maximise"}
          data-maximise
          onClick={() => win.toggleMaximize()}
          className={clsx(c, "hover:bg-bar-2", hot && "bg-bar-2")}
        >
          {max ? <IconCopy size={14} className="-scale-x-100" /> : <IconSquare size={13} />}
        </button>
      )}
      <button type="button" aria-label="Close" onClick={() => win.close()} className={clsx(c, "hover:bg-[#c42b1c] hover:text-white")}>
        <IconX size={17} />
      </button>
    </div>
  );
}
export const Mark = ({ size = 18 }: { size?: number }) => (
  <svg aria-hidden width={size} height={size} viewBox="0 0 24 24">
    <path d="M2 4h20v16H2z" fill="#ffcf00" />
    <path d="M5 7h2v10H5zm3 0h1v10H8zm3 0h3v10h-3zm4 0h1v10h-1zm2 0h2v10h-2z" fill="#17130e" />
  </svg>
);

export function TitleBar() {
  const screen = useApp((s) => s.screen);
  const tab = "press h-full px-4 text-[17px]/6 transition-colors duration-100";
  const tool = "grid size-[30px] place-items-center rounded text-on-bar-2 transition-colors duration-100 hover:bg-bar-2 hover:text-on-bar";
  return (
    <header data-tauri-drag-region className="on-bar flex h-[38px] shrink-0 items-center bg-bar text-on-bar">
      <div data-tauri-drag-region className="flex items-center gap-2 pr-4 pl-3">
        <Mark />
        <span data-tauri-drag-region className="stencil text-[19px] max-[980px]:hidden">
          Tagpress
        </span>
      </div>
      <nav aria-label="Screens" className="flex h-full">
        {TABS.map(([k, l], i) => {
          const on = screen === k || (k === "labels" && screen === "design");
          return (
            <Tip key={k} label={l} keys={`Ctrl ${i + 1}`}>
              <button
                type="button"
                aria-current={on ? "page" : undefined}
                onClick={() => (k === "print" ? openPrint() : go(k))}
                className={clsx(tab, on ? "bg-tape text-on-tape" : "hover:bg-bar-2")}
              >
                {l}
              </button>
            </Tip>
          );
        })}
      </nav>
      <div data-tauri-drag-region className="h-full flex-1" />
      <Tip label="Find any command" keys="Ctrl K">
        <button type="button" aria-label="Find any command" className={tool} onClick={() => useApp.setState({ palette: true })}>
          <IconSearch size={17} />
        </button>
      </Tip>
      <Tip label="Quick print window" keys="Ctrl Shift P">
        <button type="button" aria-label="Quick print window" className={tool} onClick={() => ipc.openQuick().catch(fail)}>
          <IconBolt size={17} />
        </button>
      </Tip>
      <Tip label="Settings" keys="Ctrl ,">
        <button type="button" aria-label="Settings" className={clsx(tool, "mr-2")} onClick={() => openDialog({ kind: "settings" })}>
          <IconSettings size={17} />
        </button>
      </Tip>
      <WindowButtons />
    </header>
  );
}

const ICONS = { ok: IconCircleCheck, error: IconAlertCircle, info: IconInfoCircle };
/** Messages and running work have their own line. They push the work up and never cover it. */
export function MessageLine() {
  const m = useApp((s) => s.message);
  const job = useApp((s) => s.job);
  const p = job?.progress;
  const Icon = m ? ICONS[m.tone] : null;
  return (
    <>
      {job && (
        <div role="status" className="relative flex h-10 shrink-0 items-center gap-3 border-t border-line-2 bg-card px-4">
          <div className="absolute inset-x-0 top-0 h-[3px] bg-press">
            <div
              className={clsx("h-full", p?.total ? "bg-tape transition-[width] duration-150" : "feed w-full")}
              style={p?.total ? { width: `${(100 * p.done) / p.total}%` } : undefined}
            />
          </div>
          <span className="press truncate text-[16px]">{job.title}</span>
          <span className="num text-ink-2">{job.stopping ? "Stopping" : p ? `${p.note}, ${p.done} of ${p.total}` : "Getting ready"}</span>
          <span className="flex-1" />
          <Button onClick={stopJob} disabled={job.stopping} className="h-7">
            Stop
          </Button>
        </div>
      )}
      {m && Icon && (
        <div
          key={m.id}
          role={m.tone === "error" ? "alert" : "status"}
          data-message={m.tone}
          className={clsx(
            "flex min-h-10 shrink-0 items-center gap-2.5 border-t border-line-2 px-4 py-1.5",
            m.tone === "error" ? "bg-stop-bg" : "bg-card",
          )}
        >
          <Icon size={18} className={clsx("shrink-0", m.tone === "error" ? "text-stop" : m.tone === "ok" ? "text-good" : "")} />
          <p className="selectable min-w-0 flex-1">
            <span className="font-medium">{m.title}</span>{" "}
            {m.body && <span className={m.tone === "error" ? "" : "text-ink-2"}>{m.body}</span>}
          </p>
          {m.action && (
            <Button
              className="h-7"
              onClick={() => {
                hush(m.id);
                m.action?.run();
              }}
            >
              {m.action.label}
            </Button>
          )}
          <button
            type="button"
            aria-label="Close this message"
            onClick={() => hush(m.id)}
            className="grid size-7 shrink-0 place-items-center rounded hover:bg-black/10"
          >
            <IconX size={15} />
          </button>
        </div>
      )}
    </>
  );
}
