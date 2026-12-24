// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

/** Numbers for work that can be stopped. Each window and each page load starts elsewhere, so none stops another's work. */
let next = (crypto.getRandomValues(new Uint32Array(1))[0] ?? 0) >>> 1;
export const jobNumber = () => next++;
