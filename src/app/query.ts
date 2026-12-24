// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { QueryClient, useQuery } from "@tanstack/react-query";
import { type Family, ipc } from "@/lib/ipc";

export const queries = new QueryClient({
  defaultOptions: { queries: { staleTime: Number.POSITIVE_INFINITY, retry: false, refetchOnWindowFocus: false } },
});
export const again = (...key: string[]) => queries.invalidateQueries({ queryKey: key });

export const useDesigns = () => useQuery({ queryKey: ["designs"], queryFn: ipc.designs });
export const useTables = () => useQuery({ queryKey: ["tables"], queryFn: ipc.tables });
export const useStarters = () => useQuery({ queryKey: ["starters"], queryFn: ipc.starters });
export const useStocks = () => useQuery({ queryKey: ["stocks"], queryFn: ipc.stocks });
export const useCounters = () => useQuery({ queryKey: ["counters"], queryFn: ipc.counters });
export const usePrinters = () => useQuery({ queryKey: ["printers"], queryFn: ipc.printers, staleTime: 5000, refetchOnWindowFocus: true });
export const useHistory = () => useQuery({ queryKey: ["history"], queryFn: ipc.history });
export const useFonts = () => useQuery<Family[]>({ queryKey: ["fonts"], queryFn: ipc.fonts });
export const useAssets = () => useQuery({ queryKey: ["assets"], queryFn: ipc.assets });
export const useSymbols = () => useQuery({ queryKey: ["symbols"], queryFn: ipc.symbols });
