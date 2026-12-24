// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { IconPhotoPlus, IconSearch } from "@tabler/icons-react";
import { useState } from "react";
import { again, useAssets, useSymbols } from "@/app/query";
import { closeDialog, type DialogState, fail, say } from "@/app/store";
import { Button, fieldClass, Kbd, TextField } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { ipc } from "@/lib/ipc";
import { open } from "@/lib/pick";
import { SHORTCUTS } from "../shell/commands";

type Of<K extends DialogState["kind"]> = Extract<DialogState, { kind: K }>;

export function AskDialog({ d }: { d: Of<"ask"> }) {
  const end = (f?: () => void) => () => {
    closeDialog();
    f?.();
  };
  return (
    <Dialog
      title={d.title}
      text={d.text}
      width={460}
      onClose={closeDialog}
      footer={
        <>
          {d.otherwise ? <Button onClick={end(d.otherwise)}>{d.no}</Button> : <Button onClick={closeDialog}>Cancel</Button>}
          <Button tone={d.danger ? "danger" : "main"} onClick={end(d.run)}>
            {d.yes}
          </Button>
        </>
      }
    />
  );
}
export function NameDialog({ d }: { d: Of<"name"> }) {
  const [v, setV] = useState(d.value);
  const done = () => {
    if (!v.trim()) return;
    closeDialog();
    d.run(v.trim());
  };
  return (
    <Dialog
      title={d.title}
      width={400}
      onClose={closeDialog}
      footer={
        <>
          <Button onClick={closeDialog}>Cancel</Button>
          <Button tone="main" disabled={!v.trim()} onClick={done}>
            {d.yes}
          </Button>
        </>
      }
    >
      <TextField
        data-autofocus
        label={d.label}
        value={v}
        onValue={setV}
        onFocus={(e) => e.target.select()}
        onKeyDown={(e) => e.key === "Enter" && done()}
      />
    </Dialog>
  );
}
export function CodeDialog({ d }: { d: Of<"code"> }) {
  return (
    <Dialog
      title={`${d.talk} code`}
      text="What a thermal printer gets for this label. Raw picture bytes show as dots."
      width={680}
      onClose={closeDialog}
      footer={
        <>
          <Button onClick={() => navigator.clipboard.writeText(d.text).then(() => say({ tone: "ok", title: "Copied the code." }), fail)}>
            Copy
          </Button>
          <Button tone="main" onClick={closeDialog}>
            Done
          </Button>
        </>
      }
    >
      <pre className="selectable max-h-[420px] overflow-auto rounded border border-line bg-field p-3 text-[12.5px] leading-snug break-all whitespace-pre-wrap">
        {d.text.length > 60_000 ? `${d.text.slice(0, 60_000)}\n…` : d.text}
      </pre>
    </Dialog>
  );
}
export function SymbolsDialog({ d }: { d: Of<"symbols"> }) {
  const groups = useSymbols().data ?? [];
  const [find, setFind] = useState("");
  const w = find.trim().toLowerCase();
  const shown = groups
    .map((g) => ({ ...g, items: g.items.filter((s) => !w || s.name.toLowerCase().includes(w) || g.name.toLowerCase().includes(w)) }))
    .filter((g) => g.items.length);
  return (
    <Dialog title="Symbols" width={640} height={560} flush onClose={closeDialog}>
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="relative border-b border-line p-3">
          <IconSearch size={16} className="pointer-events-none absolute top-[19px] left-5 text-ink-2" />
          <input
            data-autofocus
            aria-label="Find a symbol"
            placeholder="Find: milk, fragile, wash, recycle"
            value={find}
            onChange={(e) => setFind(e.target.value)}
            className={`${fieldClass} pl-8`}
          />
        </div>
        <div className="min-h-0 flex-1 overflow-auto p-3">
          {!shown.length && <p className="text-ink-2">No symbol called “{find}”. You can add your own as a picture.</p>}
          {shown.map((g) => (
            <section key={g.name} className="mb-4">
              <h3 className="press mb-1 text-[15px] text-ink-2">{g.name}</h3>
              <ul className="grid grid-cols-8 gap-1">
                {g.items.map((s) => (
                  <li key={s.id}>
                    <button
                      type="button"
                      onClick={() => {
                        closeDialog();
                        d.done(s.id);
                      }}
                      className="flex h-[76px] w-full flex-col items-center gap-1 rounded px-1 pt-2 hover:bg-hover active:bg-press"
                    >
                      <svg
                        aria-hidden
                        viewBox="0 0 24 24"
                        width={30}
                        height={30}
                        fill="none"
                        stroke="currentColor"
                        strokeWidth={1.6}
                        strokeLinecap="round"
                        strokeLinejoin="round"
                      >
                        {s.d.map((p) => (
                          <path key={p} d={p} />
                        ))}
                      </svg>
                      <span className="line-clamp-2 text-center text-xs leading-tight">{s.name}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          ))}
          <p className="text-sm text-ink-2">
            Washing symbols are trademarks of GINETEX in many countries. Ask there before selling textiles with them.
          </p>
        </div>
      </div>
    </Dialog>
  );
}
export function PicturesDialog({ d }: { d: Of<"pictures"> }) {
  const list = useAssets().data ?? [];
  const [busy, setBusy] = useState(false);
  const add = async () => {
    const path = await open({
      title: "Choose a picture",
      filters: [{ name: "Pictures", extensions: ["png", "jpg", "jpeg", "webp", "bmp", "gif"] }],
    });
    if (typeof path !== "string") return;
    setBusy(true);
    try {
      const a = await ipc.addAsset(path);
      again("assets");
      closeDialog();
      d.done(a.id, a.w, a.h);
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };
  return (
    <Dialog
      title="Pictures"
      text="PNG, JPEG, WebP, BMP or GIF. You can also drop or paste a picture onto the label."
      width={600}
      onClose={closeDialog}
      footer={
        <Button tone="main" icon={IconPhotoPlus} busy={busy} onClick={add}>
          Choose a file
        </Button>
      }
    >
      {list.length ? (
        <ul className="grid max-h-[380px] grid-cols-4 gap-2 overflow-auto">
          {list.map((a) => (
            <li key={a.id}>
              <button
                type="button"
                onClick={() => {
                  closeDialog();
                  d.done(a.id, a.w, a.h);
                }}
                className="flex w-full flex-col gap-1 rounded border border-line bg-field p-2 hover:border-ink"
              >
                <img src={`http://asset.localhost/asset/${a.id}`} alt="" className="h-20 w-full bg-white object-contain" />
                <span className="truncate text-sm">{a.name}</span>
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="py-3 text-ink-2">Pictures you use are kept here, inside Tagpress, so labels still print when the file moves.</p>
      )}
    </Dialog>
  );
}
export function KeysDialog() {
  return (
    <Dialog title="Shortcuts" width={720} onClose={closeDialog}>
      <div className="columns-2 gap-8 pb-3">
        {SHORTCUTS.map(([group, list]) => (
          <section key={group} className="mb-4 break-inside-avoid">
            <h3 className="press mb-1 text-[15px] text-ink-2">{group}</h3>
            <ul>
              {list.map(([keys, what]) => (
                <li key={what} className="flex h-7 items-center justify-between gap-3 border-b border-line">
                  <span className="truncate">{what}</span>
                  <Kbd>{keys}</Kbd>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </Dialog>
  );
}
