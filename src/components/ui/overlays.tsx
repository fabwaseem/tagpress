// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { ContextMenu } from "@base-ui/react/context-menu";
import { Dialog as D } from "@base-ui/react/dialog";
import { Menu as M } from "@base-ui/react/menu";
import { IconX } from "@tabler/icons-react";
import clsx from "clsx";
import { type ReactElement, type ReactNode, useRef } from "react";
import { type Icon, popupClass, rowClass } from "./controls";

export function Dialog({
  title,
  text,
  width = 460,
  height,
  onClose,
  children,
  footer,
  bare,
  flush,
}: {
  title: string;
  text?: ReactNode;
  width?: number;
  height?: number;
  onClose: () => void;
  children?: ReactNode;
  footer?: ReactNode;
  /** No title bar, near the top: for the command palette. */
  bare?: boolean;
  /** Content brings its own padding and scrolling. */
  flush?: boolean;
}) {
  const popup = useRef<HTMLDivElement>(null);
  return (
    <D.Root open onOpenChange={(o) => !o && onClose()}>
      <D.Portal>
        <D.Backdrop className="fixed inset-0 z-40 bg-black/40 transition-opacity duration-150 data-ending-style:opacity-0 data-starting-style:opacity-0" />
        <D.Popup
          ref={popup}
          initialFocus={() => {
            const el = popup.current;
            if (el?.contains(document.activeElement)) return false;
            return (
              el?.querySelector<HTMLElement>("[data-autofocus]") ??
              el?.querySelector<HTMLElement>("[data-main]:not(:disabled)") ??
              el ??
              true
            );
          }}
          style={{ width, height }}
          className={clsx(
            "fixed left-1/2 z-40 flex max-h-[calc(100vh-48px)] max-w-[calc(100vw-32px)] -translate-x-1/2 flex-col rounded-lg border border-line-2 bg-card shadow-float outline-none transition-[opacity,translate] duration-150 data-starting-style:opacity-0",
            bare ? "top-16" : "top-1/2 -translate-y-1/2 data-starting-style:-translate-y-[calc(50%-6px)]",
          )}
        >
          {bare ? (
            <D.Title className="sr-only">{title}</D.Title>
          ) : (
            <header className={clsx("flex items-start gap-4 px-5 pt-4", flush ? "border-b border-line pb-3" : "pb-2")}>
              <div className="min-w-0 flex-1">
                <D.Title className="stencil text-xl">{title}</D.Title>
                {text && <D.Description className="mt-1 max-w-[62ch] text-ink-2">{text}</D.Description>}
              </div>
              <D.Close
                aria-label="Close"
                className="-mt-0.5 -mr-2 grid size-[30px] shrink-0 place-items-center rounded hover:bg-hover active:bg-press"
              >
                <IconX size={17} />
              </D.Close>
            </header>
          )}
          {children && (
            <div className={clsx("min-h-0 flex-1", flush ? "flex" : "overflow-auto", !bare && !flush && "px-5 py-2")}>{children}</div>
          )}
          {footer && (
            <footer className={clsx("flex items-center justify-end gap-2 px-5 pt-3 pb-4", flush && "border-t border-line")}>
              {footer}
            </footer>
          )}
        </D.Popup>
      </D.Portal>
    </D.Root>
  );
}

export type Entry =
  { label: string; keys?: string; icon?: Icon; run: () => void; off?: boolean; danger?: boolean } | { group: string; items: Entry[] } | "-";
const list = clsx(popupClass, "z-50 min-w-52");

function entries(items: Entry[]): ReactNode[] {
  return items.map((e, i) =>
    e === "-" ? (
      <M.Separator key={i} className="mx-1 my-1 h-px bg-line" />
    ) : "group" in e ? (
      <M.Group key={e.group}>
        <M.GroupLabel className="press px-2 pt-2 pb-1 text-sm text-ink-2">{e.group}</M.GroupLabel>
        {entries(e.items)}
      </M.Group>
    ) : (
      <M.Item key={`${i} ${e.label}`} disabled={e.off} onClick={e.run} className={clsx(rowClass, e.danger && "text-stop")}>
        {e.icon && <e.icon size={16} stroke={1.75} className="shrink-0" />}
        <span className="max-w-96 flex-1 truncate">{e.label}</span>
        {e.keys && <span className="num ml-6 text-sm text-ink-2">{e.keys}</span>}
      </M.Item>
    ),
  );
}
export function Menu({
  items,
  children,
  align = "start",
  side,
}: {
  items: Entry[] | (() => Entry[]);
  children: ReactElement;
  align?: "start" | "end";
  side?: "top" | "bottom";
}) {
  return (
    <M.Root>
      <M.Trigger render={children as ReactElement<Record<string, unknown>>} />
      <M.Portal>
        <M.Positioner sideOffset={4} align={align} side={side} className="z-50 outline-none">
          <Late items={items} of={M.Popup} />
        </M.Positioner>
      </M.Portal>
    </M.Root>
  );
}
export function Context({ items, children, className }: { items: () => Entry[]; children: ReactNode; className?: string }) {
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger className={className}>{children}</ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Positioner className="z-50 outline-none">
          <Late items={items} of={ContextMenu.Popup} />
        </ContextMenu.Positioner>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
// Built only when the menu opens, so entries reflect what was clicked.
const Late = ({ items, of: Popup }: { items: Entry[] | (() => Entry[]); of: typeof M.Popup }) => (
  <Popup className={list}>{entries(typeof items === "function" ? items() : items)}</Popup>
);
