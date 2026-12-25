"use client";

import { useEffect, useState } from "react";
import { Mark } from "@/components/site/logo";
import { Button } from "@/components/ui/button";
import { useEditor } from "./store";

/** A variable of the design as text, such as `320ms`. */
const useToken = (name: string) => useEditor((s) => s.design?.css.match(new RegExp(`${name}: (.*);`))?.[1]);

const SIZE = 132;
const NAMES = ["Cards", "Menus and dialogs", "Buttons and fields"] as const;

/** Three corners inside each other at their real size, so it shows that the curves run in step. */
export function Corners() {
  const [cards, overlays, controls, round] = [useToken("--radius-xl"), useToken("--radius-lg"), useToken("--radius-md"), useToken("--radius-control")];
  // Buttons have a value of their own only when they are fully round.
  const radii = [cards, overlays, round?.startsWith("var") ? controls : round].map((size) => Number.parseFloat(size ?? "0") * 16);
  return (
    <svg viewBox={`0 0 288 ${SIZE}`} role="img" aria-label={NAMES.map((name, i) => `${name}: ${radii[i]} px`).join(", ")} className="w-full fill-none stroke-foreground">
      {NAMES.map((name, i) => {
        const [at, r] = [1 + i * 34, radii[i]!];
        return (
          <g key={name}>
            <path d={`M${at} ${SIZE}V${at + r}a${r} ${r} 0 0 1 ${r}-${r}H288`} strokeWidth="1.5" />
            <text x={at + 26} y={at + 22} className="fill-muted-foreground stroke-none text-label-sm">
              {name}
            </text>
            <text x="288" y={at + 22} textAnchor="end" className="fill-muted-foreground stroke-none text-label-sm tabular-nums">
              {radii[i]} px
            </text>
          </g>
        );
      })}
    </svg>
  );
}

/** A weight that moves the way the design's menus and dialogs do. */
export function Swing() {
  const [end, setEnd] = useState(false);
  const [duration, ease] = [useToken("--transition-duration-slow"), useToken("--ease-enter")];
  const move = () => setEnd((e) => !e);
  useEffect(move, [duration, ease]);
  return (
    <div className="flex flex-col items-start gap-stack-md">
      <div aria-hidden className="w-full border-t-thin border-border-strong pe-icon-lg">
        <div className={`editor-swing ${end ? "translate-x-full" : ""}`} style={{ transitionDuration: duration, transitionTimingFunction: ease }}>
          <Mark className="-ms-px size-icon-lg text-link" />
        </div>
      </div>
      <Button variant="secondary" size="sm" onClick={move}>
        Move it again
      </Button>
    </div>
  );
}
