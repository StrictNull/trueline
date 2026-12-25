"use client";

import { useEffect, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Field, FieldLabel } from "@/components/ui/field";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import type { Design, Mode, Pair } from "@/lib/engine";
import { pairName } from "./names";
import { type View, look, useEditor } from "./store";

/** The design once it has been still for a moment. Lists are for reading, so they do not run along with a slider. */
function useStill(design: Design | undefined) {
  const [still, setStill] = useState(design);
  useEffect(() => {
    const timer = setTimeout(() => setStill(design), still ? 160 : 0);
    return () => clearTimeout(timer);
  }, [design]);
  return still;
}

const FEW = 5;
const MODE = { light: "light mode", dark: "dark mode" };

export function Results() {
  const design = useStill(useEditor((s) => s.design));
  const { theme, contrast } = useEditor((s) => s.view.modes);
  const mode = design?.modes.find((m) => m.theme === theme && m.contrast === contrast);
  return (
    <aside aria-label="Results" className="editor-results border-s-thin border-border bg-background px-gutter py-5">
      {design && mode && (
        <div className="flex flex-col gap-stack-lg">
          <Readable mode={mode} />
          {design.notes.length > 0 && <Notes notes={design.notes} />}
          <Vision />
        </div>
      )}
    </aside>
  );
}

function Readable({ mode }: { mode: Mode }) {
  const [all, setAll] = useState(false);
  const list = useId();
  const pairs = mode.pairs.toSorted((a, b) => a.ratio / a.min - b.ratio / b.min);
  const passing = pairs.filter((p) => p.passes).length;
  return (
    <section className="flex flex-col gap-stack-md">
      <div className="flex flex-col gap-1">
        <h2 className="text-balance text-heading-md">
          {passing === pairs.length ? `All ${pairs.length} colour pairs are easy to read` : `${passing} of ${pairs.length} colour pairs are easy to read`}
        </h2>
        <p className="text-pretty text-body-sm text-muted-foreground">
          Measured in {MODE[mode.theme]}
          {mode.contrast === "more" && " with more contrast"}. Closest to the limit first.
        </p>
      </div>
      <ul id={list} className="flex flex-col">
        {pairs.slice(0, all ? undefined : FEW).map((pair) => (
          <PairRow key={pair.foreground + pair.background} pair={pair} colors={mode.colors} />
        ))}
      </ul>
      <Button variant="secondary" size="sm" className="self-start" aria-expanded={all} aria-controls={list} onClick={() => setAll(!all)}>
        {all ? `Show the first ${FEW}` : `Show all ${pairs.length}`}
      </Button>
    </section>
  );
}

function PairRow({ pair, colors }: { pair: Pair; colors: Mode["colors"] }) {
  const { foreground, background, ratio, min } = pair;
  const [front, back] = [colors[foreground], colors[background]];
  return (
    <li className="flex items-center gap-inline-md border-t-thin border-border py-2">
      {/* On the page colour, because some backgrounds are see-through. */}
      <span aria-hidden className="shrink-0 overflow-hidden rounded-sm border border-thin border-border" style={{ background: colors["color.surface.page"] }}>
        <span className="grid h-7 w-9 place-items-center text-label-md" style={{ background: back, color: front }}>
          {min >= 4.5 ? "Aa" : <span className="size-icon-sm rounded-sm border border-thick border-current" />}
        </span>
      </span>
      <span className="min-w-0 flex-1 text-pretty text-body-sm">{pairName(foreground, background)}</span>
      <span className="text-end text-body-sm tabular-nums">
        <span className="block">{ratio.toFixed(1)}:1</span>
        <span className="block text-caption-md text-muted-foreground">needs {min}</span>
      </span>
    </li>
  );
}

function Notes({ notes }: { notes: string[] }) {
  return (
    <section className="flex flex-col gap-stack-sm">
      <h2 className="text-heading-sm">What was adjusted for you</h2>
      <ul className="flex flex-col gap-2 text-pretty text-body-sm text-muted-foreground">
        {notes.map((note) => (
          <li key={note}>{note}</li>
        ))}
      </ul>
    </section>
  );
}

const EYES: Record<View["vision"], string> = {
  full: "Full colour vision",
  deuteranopia: "Green-blind, most common",
  protanopia: "Red-blind",
  tritanopia: "Blue-blind, rare",
};

function Vision() {
  const vision = useEditor((s) => s.view.vision);
  return (
    <Field>
      <FieldLabel>See the preview with</FieldLabel>
      <Select value={vision} onValueChange={(next) => next && look({ vision: next })} items={EYES}>
        <SelectTrigger size="sm">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {Object.entries(EYES).map(([value, label]) => (
            <SelectItem key={value} value={value}>
              {label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

/** Matrices from Machado, Oliveira and Fernandes (2009), the same as in the engine. */
const MATRICES = {
  protanopia: "0.152286 1.052583 -0.204868 0 0 0.114503 0.786281 0.099216 0 0 -0.003882 -0.048116 1.051998 0 0 0 0 0 1 0",
  deuteranopia: "0.367322 0.860646 -0.227968 0 0 0.280085 0.672501 0.047413 0 0 -0.011820 0.042940 0.968881 0 0 0 0 0 1 0",
  tritanopia: "1.255528 -0.076749 -0.178779 0 0 -0.078411 0.930809 0.147602 0 0 0.004733 0.691367 0.303900 0 0 0 0 0 1 0",
};

export function VisionFilters() {
  return (
    <svg aria-hidden className="absolute size-0">
      {Object.entries(MATRICES).map(([id, values]) => (
        <filter key={id} id={id} colorInterpolationFilters="linearRGB">
          <feColorMatrix values={values} />
        </filter>
      ))}
    </svg>
  );
}
