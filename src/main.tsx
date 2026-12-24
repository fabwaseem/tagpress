// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Tooltip } from "@base-ui/react/tooltip";
import { QueryClientProvider } from "@tanstack/react-query";
import { MotionConfig } from "motion/react";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "@/app/App";
import { queries } from "@/app/query";
import "./styles/app.css";

const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <StrictMode>
      <QueryClientProvider client={queries}>
        <MotionConfig reducedMotion="user">
          <Tooltip.Provider delay={450}>
            <App />
          </Tooltip.Provider>
        </MotionConfig>
      </QueryClientProvider>
    </StrictMode>,
  );

// Tests reach the same stores as the page does. Release builds drop this.
if (import.meta.env.DEV)
  Promise.all([
    import("@/app/store"),
    import("@/app/query"),
    import("@/features/designer/editor"),
    import("@/features/library/actions"),
    import("@/features/print/PrintScreen"),
    import("@/features/records/RecordsScreen"),
    import("@/lib/ipc"),
  ]).then((m) => Object.assign(window, { __tp: Object.assign({}, ...m) }));
