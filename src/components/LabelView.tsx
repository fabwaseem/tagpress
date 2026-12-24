// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import clsx from "clsx";
import { memo, useId } from "react";
import type { Label, Piece } from "@/lib/ipc";

const matrix = (m: number[]) => `matrix(${m.join(" ")})`;

/** The drawing of one object, in millimetres. */
export const PieceView = memo(function PieceView({ piece, shift }: { piece: Piece; shift?: string }) {
  const id = useId();
  return (
    <g data-piece={piece.id} transform={shift}>
      {piece.marks.map((m, i) =>
        m.t === "fill" ? (
          <path key={i} d={m.d} fill={m.c} />
        ) : m.t === "line" ? (
          <path key={i} d={m.d} fill="none" stroke={m.c} strokeWidth={m.w} strokeDasharray={m.dash ? `${m.dash} ${m.dash}` : undefined} />
        ) : (
          <g key={i} transform={matrix(m.turn)}>
            <clipPath id={`${id}${i}`}>
              <rect x={m.clip[0]} y={m.clip[1]} width={m.clip[2]} height={m.clip[3]} />
            </clipPath>
            <g clipPath={`url(#${id}${i})`}>
              <image href={`http://asset.localhost/${m.src}`} width={m.w} height={m.h} preserveAspectRatio="none" transform={matrix(m.m)} />
            </g>
          </g>
        ),
      )}
    </g>
  );
});

/** A finished label on its paper, cut to shape. */
export const LabelView = memo(function LabelView({
  label,
  paper,
  width,
  height,
  title,
  flat,
  className,
}: {
  label: Label;
  paper: string;
  width: number;
  height?: number;
  title?: string;
  /** Still on a sheet, so no shadow. */
  flat?: boolean;
  className?: string;
}) {
  const id = useId();
  return (
    <svg
      role="img"
      aria-label={title ?? "Label"}
      viewBox={`0 0 ${label.w} ${label.h}`}
      width={width}
      height={height ?? (width * label.h) / label.w}
      className={clsx("block shrink-0 overflow-visible", !flat && "label-shadow", className)}
    >
      <path d={label.outline} fill={paper} fillRule="evenodd" />
      <clipPath id={id}>
        <path d={label.outline} clipRule="evenodd" />
      </clipPath>
      <g clipPath={`url(#${id})`}>
        {label.pieces.map((p) => (
          <PieceView key={p.id} piece={p} />
        ))}
      </g>
    </svg>
  );
});

/** Largest size that fits a box, never past `most` pixels per millimetre. */
export function fitted(w: number, h: number, boxW: number, boxH: number, most = 12) {
  const k = Math.min(boxW / w, boxH / h, most);
  return { width: w * k, height: h * k, k };
}
