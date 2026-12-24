// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect } from "react";
import { CheckScreen } from "@/features/check/CheckScreen";
import { DesignScreen } from "@/features/designer/DesignScreen";
import { draw, save } from "@/features/designer/editor";
import { PrinterDialog } from "@/features/dialogs/PrinterDialog";
import { SizeDialog } from "@/features/dialogs/SizeDialog";
import { AskDialog, CodeDialog, KeysDialog, NameDialog, PicturesDialog, SymbolsDialog } from "@/features/dialogs/small";
import { ColumnsDialog, CountersDialog, ImportDialog, NewTableDialog, PasteDialog } from "@/features/dialogs/tables";
import { HistoryScreen } from "@/features/history/HistoryScreen";
import { newLabel, openFile, openPrint } from "@/features/library/actions";
import { LibraryScreen } from "@/features/library/LibraryScreen";
import { PrintScreen } from "@/features/print/PrintScreen";
import { QuickWindow } from "@/features/quick/QuickWindow";
import { RecordsScreen } from "@/features/records/RecordsScreen";
import { SettingsDialog } from "@/features/settings/SettingsDialog";
import { Palette } from "@/features/shell/Palette";
import { MessageLine, TitleBar } from "@/features/shell/Shell";
import { ipc } from "@/lib/ipc";
import { again } from "./query";
import { type DialogState, fail, go, openDialog, useApp } from "./store";

const quick = location.search.includes("quick");
const night = matchMedia("(prefers-color-scheme: dark)");
function dress() {
  const t = useApp.getState().settings.theme ?? "system";
  document.documentElement.dataset.theme = t === "dark" || (t === "system" && night.matches) ? "dark" : "light";
}

function useStart() {
  const ready = useApp((s) => !!s.boot);
  const theme = useApp((s) => s.settings.theme);
  // biome-ignore lint/correctness/useExhaustiveDependencies: follows the setting
  useEffect(dress, [theme]);
  useEffect(() => {
    ipc.boot().then(
      (boot) => {
        useApp.setState({ boot, settings: boot.settings });
        dress();
        for (const f of boot.files) openFile(f);
        // Not from an animation frame: a hidden window gets none.
        setTimeout(() => getCurrentWindow().show(), 30);
      },
      (e) => {
        getCurrentWindow().show();
        fail(e);
      },
    );
    night.addEventListener("change", dress);
    const off = [
      listen("fonts", () => {
        again("fonts");
        again("thumbs");
        draw();
      }),
      listen<string>("theme", (e) => useApp.setState((s) => ({ settings: { ...s.settings, theme: e.payload } }))),
      listen<string[]>("open-files", (e) => {
        for (const f of e.payload) openFile(f);
      }),
      // The other window may have printed or changed things.
      getCurrentWindow().onFocusChanged(({ payload }) => {
        if (payload) for (const k of ["history", "counters"]) again(k);
      }),
    ];
    return () => {
      night.removeEventListener("change", dress);
      for (const o of off) o.then((f) => f());
    };
  }, []);
  return ready;
}

function useKeys() {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const s = useApp.getState();
      const ctrl = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();
      const map: Record<string, () => void> = {
        k: () => useApp.setState({ palette: !s.palette }),
        "1": () => go("labels"),
        "2": () => go("records"),
        "3": () => go("check"),
        "4": () => openPrint(),
        "5": () => go("history"),
        n: newLabel,
        o: () => openFile(),
        p: () => (e.shiftKey ? ipc.openQuick().catch(fail) : openPrint()),
        ",": () => openDialog({ kind: "settings" }),
        s: () => save(),
        f: () => document.querySelector<HTMLInputElement>("[data-find]")?.focus(),
      };
      const run = e.key === "F1" ? () => openDialog({ kind: "keys" }) : ctrl && !e.altKey ? map[k] : undefined;
      if (e.key === "F5" || e.key === "F7" || (ctrl && (k === "r" || k === "g" || k === "j" || k === "u"))) return e.preventDefault();
      if (!run) return;
      e.preventDefault();
      if (!s.dialog || k === "k") run();
    };
    // The page is an app: nothing of the browser shows through.
    const menu = (e: MouseEvent) => !(e.target as HTMLElement).closest("input,textarea,.selectable") && e.preventDefault();
    window.addEventListener("keydown", key);
    window.addEventListener("contextmenu", menu);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("contextmenu", menu);
    };
  }, []);
}

export function App() {
  const ready = useStart();
  if (!ready) return <MessageLine />;
  return quick ? (
    <>
      <QuickWindow />
      <Dialogs />
    </>
  ) : (
    <Main />
  );
}
function Main() {
  useKeys();
  const screen = useApp((s) => s.screen);
  const palette = useApp((s) => s.palette);
  return (
    <div className="flex h-full flex-col">
      <TitleBar />
      <main className="flex min-h-0 flex-1 flex-col">
        {screen === "labels" && <LibraryScreen />}
        {screen === "design" && <DesignScreen />}
        {screen === "records" && <RecordsScreen />}
        {screen === "check" && <CheckScreen />}
        {screen === "print" && <PrintScreen />}
        {screen === "history" && <HistoryScreen />}
      </main>
      <MessageLine />
      <Dialogs />
      {palette && <Palette />}
    </div>
  );
}
function Dialogs() {
  const d = useApp((s) => s.dialog);
  return d && <One d={d} />;
}
function One({ d }: { d: DialogState }) {
  switch (d.kind) {
    case "settings":
      return <SettingsDialog at={d.at} />;
    case "size":
      return <SizeDialog d={d} />;
    case "import":
      return <ImportDialog path={d.path} />;
    case "paste":
      return <PasteDialog />;
    case "newTable":
      return <NewTableDialog />;
    case "columns":
      return <ColumnsDialog table={d.table} />;
    case "counters":
      return <CountersDialog />;
    case "printer":
      return <PrinterDialog printer={d.printer} />;
    case "symbols":
      return <SymbolsDialog d={d} />;
    case "pictures":
      return <PicturesDialog d={d} />;
    case "keys":
      return <KeysDialog />;
    case "code":
      return <CodeDialog d={d} />;
    case "ask":
      return <AskDialog d={d} />;
    case "name":
      return <NameDialog key={d.title} d={d} />;
  }
}
