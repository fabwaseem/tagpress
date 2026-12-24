// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import clsx from "clsx";
import { type ReactNode, useEffect, useRef, useState } from "react";

/**
 * A web of labels on its liner, coming off a roll at the right. The front label sits at the
 * peeling edge; when `at` moves on, it lifts off while the web follows.
 */
export function Roll({
  at,
  total,
  pitch,
  width,
  height,
  label,
  onPick,
  steady,
}: {
  at: number;
  total: number;
  pitch: number;
  width: number;
  height: number;
  label: (i: number) => ReactNode;
  onPick?: (i: number) => void;
  /** Work in progress: always peel, however fast. */
  steady?: boolean;
}) {
  const last = useRef({ at, time: 0 });
  const [peel, setPeel] = useState<number | null>(null);
  const [glide, setGlide] = useState(false);
  useEffect(() => {
    const was = last.current;
    if (was.at === at) return;
    const t = performance.now();
    // Holding a key down, or jumping far, is a plain cut.
    const slow = steady || t - was.time > 320;
    last.current = { at, time: t };
    setGlide(slow && Math.abs(at - was.at) <= (steady ? 50 : 6));
    setPeel(slow && at > was.at ? at - 1 : null);
    const done = setTimeout(() => setPeel(null), 240);
    return () => clearTimeout(done);
  }, [at, steady]);

  const size = Math.min(height * 1.12, 230);
  const left = 46;
  const from = Math.max(0, at - 1);
  const to = Math.min(total - 1, at + Math.ceil(width / pitch));
  const items = [];
  for (let i = from; i <= to; i++) items.push(i);
  return (
    <div className="absolute inset-0" style={{ perspective: 700 }}>
      {/* The liner, and the roll it comes from. */}
      <div className="absolute right-0 bg-[#d8c39a]" style={{ left: left - 12, top: `calc(50% - ${height / 2}px)`, height }} />
      <div
        className="absolute w-1.5 rounded-sm bg-[#8a8073]"
        style={{ left: left - 16, top: `calc(50% - ${height / 2 + 5}px)`, height: height + 10 }}
      />
      {items.map((i) => {
        const gone = i < at;
        const inner = (
          <>
            <span className={clsx("block", gone && "opacity-0")}>{label(i)}</span>
            {gone && <span className="absolute inset-0 rounded-sm border border-dashed border-[#a58c5c]" />}
          </>
        );
        const style = {
          transform: `translate(${left + (i - at) * pitch}px, -50%)`,
          transition: glide ? "transform 200ms cubic-bezier(.3,.7,.3,1)" : "none",
        };
        return onPick && !gone ? (
          <button
            key={i}
            type="button"
            aria-label={`Show record ${i + 1}`}
            aria-current={i === at}
            onClick={() => onPick(i)}
            className="absolute top-1/2 left-0 block"
            style={style}
          >
            {inner}
            {i === at && <span className="absolute inset-x-0 -bottom-[7px] h-[3px] bg-on-tape" />}
          </button>
        ) : (
          <div key={i} className="absolute top-1/2 left-0" style={style}>
            {inner}
          </div>
        );
      })}
      {peel !== null && peel >= 0 && (
        <div key={peel} className="peel pointer-events-none absolute top-1/2" style={{ left }}>
          {label(peel)}
        </div>
      )}
      <svg
        aria-hidden
        className="absolute"
        style={{ right: -size * 0.42, top: `calc(50% - ${size / 2}px)` }}
        width={size}
        height={size}
        viewBox="0 0 100 100"
      >
        <circle cx={50} cy={50} r={49} fill="#e9dabb" stroke="#17130e" />
        {[43, 37, 31, 25].map((r) => (
          <circle key={r} cx={50} cy={50} r={r} fill="none" stroke="#c2aa7a" />
        ))}
        <circle cx={50} cy={50} r={19} fill="#a87d4b" stroke="#6d4d28" strokeWidth={2.5} />
        <circle cx={50} cy={50} r={13} fill="#17130e" />
      </svg>
    </div>
  );
}
