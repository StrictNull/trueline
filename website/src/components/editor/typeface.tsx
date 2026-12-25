"use client";

import { Field, FieldLabel } from "@/components/ui/field";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { FONTS, type FontUse, fontFamily, loadFont } from "@/lib/fonts";
import { Range } from "./choice";
import type { Recipe } from "./recipe";
import { change, useRecipe } from "./store";

const NONE = "";
/** What an empty choice means, for each use. */
const USES = [
  ["heading", "Headings", "Same as the text"],
  ["text", "Text", "The reader's system font"],
  ["code", "Code", "The reader's system font"],
] as const satisfies readonly (readonly [FontUse, string, string])[];

export function Typeface() {
  const { type } = useRecipe();
  const set = (next: Partial<Recipe["type"]>, name?: string) => change({ type: { ...type, ...next } }, name);
  return (
    <>
      {USES.map(([use, label, empty]) => (
        <FontList key={use} use={use} label={label} empty={empty} value={type[use]} onChange={(font) => set({ [use]: font })} />
      ))}
      <Range label="Weight of headings" value={type.weight} min={400} max={900} step={100} format={{ useGrouping: false }} onChange={(weight) => set({ weight }, "weight")} />
      <Range label="Size of text" value={type.base} min={14} max={20} step={0.5} unit="px" onChange={(base) => set({ base }, "base")} />
      <div className="flex flex-col gap-stack-sm">
        <Range label="Steps between sizes" value={type.ratio} min={1.05} max={1.5} step={0.01} onChange={(ratio) => set({ ratio }, "ratio")} />
        <Scale {...type} />
      </div>
    </>
  );
}

type ListProps = { use: FontUse; label: string; empty: string; value: string | null; onChange: (font: string | null) => void };

/** Every name is set in its own typeface, so the list loads them all, but only when it opens. */
function FontList({ use, label, empty, value, onChange }: ListProps) {
  const fonts = FONTS.filter((font) => font.uses.includes(use));
  const known = value === null || fonts.some((font) => font.name === value);
  const load = () => fonts.forEach((font) => void loadFont(font.name));
  if (value) void loadFont(value);
  return (
    <Field>
      <FieldLabel>{label}</FieldLabel>
      <Select value={value ?? NONE} onValueChange={(font) => onChange(font || null)} onOpenChange={(open) => open && load()}>
        <SelectTrigger onPointerEnter={load}>
          <SelectValue>
            {(font: string) => <span style={font ? { fontFamily: fontFamily(font) } : undefined}>{font || empty}</span>}
          </SelectValue>
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={NONE}>{empty}</SelectItem>
          {!known && <SelectItem value={value}>{value}, from your link</SelectItem>}
          {fonts.map(({ name, look }) => (
            <SelectItem key={name} value={name}>
              <span className="flex flex-col py-1">
                <span className="text-body-lg" style={{ fontFamily: fontFamily(name) }}>
                  {name}
                </span>
                <span className="text-caption-md text-muted-foreground">{look}</span>
              </span>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

/** The sizes of text, large text and three headings, standing on one line. */
function Scale({ base, ratio, heading, text, weight }: Recipe["type"]) {
  const font = heading ?? text;
  return (
    <p aria-hidden className="editor-scale" style={{ fontFamily: font ? fontFamily(font) : undefined, fontWeight: weight }}>
      {[0, 0.5, 1.8, 2.8, 4.9].map((step) => (
        <span key={step} style={{ fontSize: base * ratio ** step }}>
          A
        </span>
      ))}
    </p>
  );
}
