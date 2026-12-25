"use client";

import { Plus } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Field, FieldLabel } from "@/components/ui/field";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { Choice, DEGREES, PERCENT, Range } from "./choice";
import { read, write } from "./oklch";
import { Picker } from "./picker";
import { ACTIONS } from "./pictures";
import { change, useRecipe } from "./store";

export function Colour() {
  const { brand, accent, neutral, "main-action": action } = useRecipe();
  const [which, setWhich] = useState("brand");
  const hue = neutral.hue ?? Math.round(read(brand).h);
  return (
    <>
      <div className="flex flex-col gap-stack-md">
        <ToggleGroup variant="segmented" size="sm" aria-label="Which colour" value={[which]} onValueChange={([next]) => next && setWhich(next)} className="w-full">
          <ToggleGroupItem value="brand">
            <Swatch css={brand} />
            Brand
          </ToggleGroupItem>
          <ToggleGroupItem value="accent">
            {accent && <Swatch css={accent} />}
            Second colour
          </ToggleGroupItem>
        </ToggleGroup>
        {which === "brand" ? (
          <Picker key="brand" label="Brand colour" value={brand} onChange={(css, name) => change({ brand: css }, name)} />
        ) : accent ? (
          <>
            <Picker key="accent" label="Second colour" value={accent} onChange={(css, name) => change({ accent: css }, name)} />
            <Button variant="secondary" size="sm" className="self-start" onClick={() => change({ accent: null })}>
              Remove the second colour
            </Button>
          </>
        ) : (
          <div className="flex flex-col items-start gap-stack-md rounded-control bg-muted p-inset-md">
            <p className="text-pretty text-body-sm">Marks what is chosen or selected, and is used in charts. Without it, the brand colour does both.</p>
            <Button variant="secondary" size="sm" onClick={() => change({ accent: opposite(brand) })}>
              <Plus aria-hidden />
              Add a second colour
            </Button>
          </div>
        )}
      </div>
      <Range
        label="Tint of the greys"
        value={neutral.strength}
        min={0}
        max={1}
        step={0.01}
        format={PERCENT}
        onChange={(strength) => change({ neutral: { ...neutral, strength } }, "greys")}
      />
      {neutral.strength > 0 && (
        <Field orientation="horizontal">
          <FieldLabel className="flex-1">Greys follow the brand</FieldLabel>
          <Switch checked={neutral.hue === null} onCheckedChange={(on) => change({ neutral: { ...neutral, hue: on ? null : hue } })} />
        </Field>
      )}
      {neutral.strength > 0 && neutral.hue !== null && (
        <Range
          label="Hue of the greys"
          value={hue}
          min={0}
          max={360}
          step={1}
          format={DEGREES}
          onChange={(next) => change({ neutral: { ...neutral, hue: next } }, "grey hue")}
        />
      )}
      <Choice
        label="Main button"
        value={action}
        options={[
          ["brand", "Brand colour", ACTIONS(brand).brand],
          ["ink", "Ink", ACTIONS(brand).ink],
        ]}
        onChange={(next) => change({ "main-action": next })}
      />
    </>
  );
}

export function Swatch({ css }: { css: string }) {
  return <span aria-hidden className="size-icon-sm rounded-sm border border-thin border-border-strong" style={{ background: css }} />;
}

/** Far away on the colour wheel, and light enough to stand next to the brand colour. */
function opposite(brand: string) {
  const { l, c, h } = read(brand);
  return write({ l: Math.max(0.6, l), c: Math.max(0.14, c), h: (h + 150) % 360 });
}
