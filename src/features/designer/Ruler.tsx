// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { memo } from "react";
import { MM, ticks, type Units } from "@/lib/units";

interface Props {
  down?: boolean;
  length: number;
  origin: number;
  z: number;
  u: Units;
  span: number;
  mark?: number;
}
/** Real millimetres or inches along one side. The label's own length is paper white. */
export const Ruler = memo(function Ruler({ down, length, origin, z, u, span, mark }: Props) {
  const { minor, major } = ticks(z, u);
  const out = [];
  const [from, to] = [Math.floor(-origin / z / minor), Math.ceil((length - origin) / z / minor)];
  for (let i = from; i <= to; i++) {
    const v = i * minor;
    const big = Math.abs(v / major - Math.round(v / major)) < 0.001;
    const p = Math.round(origin + v * z) + 0.5;
    if (p < 20) continue;
    out.push(<path key={i} d={down ? `M${big ? 6 : 14} ${p}H20` : `M${p} ${big ? 6 : 14}V20`} />);
    if (!big) continue;
    const text = String(Math.round((u === "mm" ? v : v / MM) * 1000) / 1000);
    out.push(
      <text
        key={`t${i}`}
        {...(down ? { transform: `translate(9 ${p + 3}) rotate(-90)`, textAnchor: "end" as const } : { x: p + 3, y: 11 })}
        stroke="none"
      >
        {text}
      </text>,
    );
  }
  return (
    <svg
      aria-hidden
      width={down ? 20 : length}
      height={down ? length : 20}
      className="num pointer-events-none absolute top-0 left-0 bg-card text-[10.5px]"
      style={{ fill: "var(--ink-2)", stroke: "var(--line-2)" }}
    >
      <rect
        {...(down ? { x: 0, y: origin, width: 20, height: span * z } : { x: origin, y: 0, width: span * z, height: 20 })}
        fill="var(--field)"
        stroke="none"
      />
      {out}
      <path d={down ? `M19.5 0V${length}` : `M0 19.5H${length}`} />
      {mark !== undefined && <path d={down ? `M0 ${origin + mark * z}H20` : `M${origin + mark * z} 0V20`} stroke="var(--ink)" />}
    </svg>
  );
});
