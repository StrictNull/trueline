"use client";

import { Pipette } from "lucide-react";
import { type CSSProperties, type KeyboardEvent, type PointerEvent, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { ask } from "@/lib/engine";
import { DEGREES, Range } from "./choice";
import { type Lch, STRONGEST, paint, read, strongest, translate, write } from "./oklch";

type Props = { label: string; value: string; onChange: (css: string, name?: string) => void };

/** Every colour a screen can show, one hue at a time. */
export function Picker({ label, value, onChange }: Props) {
  // Grey has no hue and black has no strength, so the handles remember where they were.
  const wanted = useRef<Lch>(undefined);
  const colour = useMemo(() => {
    const now = read(value);
    const last = wanted.current;
    if (last && write(last) === value) return { ...now, h: last.h };
    wanted.current = now;
    return now;
  }, [value]);
  const move = (to: Partial<Lch>) => {
    wanted.current = { ...wanted.current!, ...to };
    onChange(write(wanted.current), label);
  };

  return (
    <div className="flex flex-col gap-stack-md">
      <Area colour={colour} onMove={move} />
      <Range
        label="Hue"
        value={Math.round(colour.h)}
        min={0}
        max={360}
        step={1}
        format={DEGREES}
        onChange={(h) => move({ h })}
        className="editor-hue"
        style={{ "--hues": hues(colour) } as CSSProperties}
      />
      <Text label={label} value={value} onChange={onChange} />
    </div>
  );
}

/** What this lightness and strength look like at every hue. */
function hues({ l, c }: Lch) {
  const stops = Array.from({ length: 37 }, (_, i) => write({ l, c, h: i * 10 }));
  return `linear-gradient(to right, ${stops.join(", ")})`;
}

const inputs = [
  ["Strength", "c", STRONGEST],
  ["Lightness", "l", 1],
] as const;

function Area({ colour, onMove }: { colour: Lch; onMove: (to: Partial<Lch>) => void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const first = useRef<HTMLInputElement>(null);
  const hue = Math.round(colour.h);
  useEffect(() => paint(canvas.current!, hue), [hue]);

  const point = (event: PointerEvent) => {
    const { left, top, width, height } = box.current!.getBoundingClientRect();
    const l = 1 - Math.min(1, Math.max(0, (event.clientY - top) / height));
    const c = Math.min(1, Math.max(0, (event.clientX - left) / width)) * STRONGEST;
    onMove({ l, c: Math.min(c, strongest(l, colour.h)) });
  };
  return (
    <div
      ref={box}
      role="group"
      aria-label="Strength and lightness"
      className="editor-area relative cursor-crosshair touch-none rounded-control bg-muted"
      onPointerDown={(event) => {
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
        first.current!.focus({ preventScroll: true });
        point(event);
      }}
      onPointerMove={(event) => event.currentTarget.hasPointerCapture(event.pointerId) && point(event)}
    >
      <canvas ref={canvas} width={288} height={160} aria-hidden className="size-full rounded-control" />
      <div
        className="editor-handle has-focus-visible:outline-focus has-focus-visible:outline-ring has-focus-visible:outline-solid"
        style={{ left: `${(colour.c / STRONGEST) * 100}%`, top: `${(1 - colour.l) * 100}%`, background: write(colour) }}
      >
        {inputs.map(([name, part, most]) => (
          <input
            key={name}
            ref={part === "c" ? first : undefined}
            type="range"
            aria-label={name}
            aria-valuetext={`${Math.round((colour[part] / most) * 100)} percent`}
            min={0}
            max={1}
            step={0.005}
            value={colour[part] / most}
            onChange={(event) => onMove({ [part]: Number(event.target.value) * most })}
            onKeyDown={(event) => cross(event, part, colour, onMove)}
            className="sr-only"
          />
        ))}
      </div>
    </div>
  );
}

/** The handle moves in two directions, so all four arrows work, whichever of the two has focus. */
function cross(event: KeyboardEvent, part: "l" | "c", colour: Lch, onMove: (to: Partial<Lch>) => void) {
  const step = event.shiftKey ? 0.05 : 0.01;
  const { key } = event;
  if (part === "c" && (key === "ArrowUp" || key === "ArrowDown")) {
    event.preventDefault();
    onMove({ l: Math.min(1, Math.max(0, colour.l + (key === "ArrowUp" ? step : -step))) });
  }
  if (part === "l" && (key === "ArrowLeft" || key === "ArrowRight")) {
    event.preventDefault();
    onMove({ c: Math.min(STRONGEST, Math.max(0, colour.c + (key === "ArrowRight" ? step : -step) * STRONGEST)) });
  }
}

type EyeDropper = { open: () => Promise<{ sRGBHex: string }> };

function Text({ label, value, onChange }: Props) {
  const [draft, setDraft] = useState<string>();
  const [error, setError] = useState<string>();
  const [dropper, setDropper] = useState<EyeDropper>();
  useEffect(() => {
    if ("EyeDropper" in window) setDropper(new (window.EyeDropper as new () => EyeDropper)());
  }, []);
  // The engine decides what a colour is. It is asked while someone types, and complains only when they are done.
  const take = async (text: string, done: boolean) => {
    if (!text.trim() || text === value) return done && reset();
    try {
      const { recipe } = await ask("design", { brand: text.trim() });
      setError(undefined);
      onChange(recipe.brand, `${label} text`);
      if (done) reset();
    } catch (reason) {
      const known = translate(text);
      if (known) onChange(known, `${label} text`);
      if (known && done) reset();
      if (!known && done) setError(`${(reason as Error).message}.`);
    }
  };
  const reset = () => {
    setDraft(undefined);
    setError(undefined);
  };
  return (
    <Field invalid={!!error}>
      <FieldLabel>{label}</FieldLabel>
      <div className="flex gap-inline-sm">
        <Input
          value={draft ?? value}
          spellCheck={false}
          autoComplete="off"
          onChange={(event) => {
            setDraft(event.target.value);
            void take(event.target.value, false);
          }}
          onFocus={(event) => event.target.select()}
          onBlur={() => draft !== undefined && take(draft, true)}
          onKeyDown={(event) => {
            if (event.key === "Enter") void take(event.currentTarget.value, true);
            if (event.key === "Escape") reset();
          }}
        />
        {dropper && (
          <Button
            variant="secondary"
            iconOnly
            aria-label="Pick a colour from the screen"
            onClick={() => dropper.open().then(({ sRGBHex }) => onChange(sRGBHex), () => {})}
          >
            <Pipette aria-hidden />
          </Button>
        )}
      </div>
      {error && <FieldError match>{error}</FieldError>}
    </Field>
  );
}
