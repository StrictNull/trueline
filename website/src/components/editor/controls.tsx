"use client";

import { Lock, LockOpen } from "lucide-react";
import type { ReactNode } from "react";
import { Accordion, AccordionItem, AccordionPanel, AccordionTrigger } from "@/components/ui/accordion";
import { Field, FieldDescription, FieldLabel, FieldText } from "@/components/ui/field";
import { Switch } from "@/components/ui/switch";
import { Choice, Range } from "./choice";
import { Corners, Swing } from "./demos";
import { Colour, Swatch } from "./colour";
import { CONTRASTS, DENSITIES, LINES, MOTIONS, SHADOWS, SURFACES } from "./pictures";
import { DEFAULT_RECIPE, type Group, type Recipe, same } from "./recipe";
import { Start } from "./start";
import { change, toggleLock, useEditor, useRecipe } from "./store";
import { Typeface } from "./typeface";

const name = (word: string) => word[0]!.toUpperCase() + word.slice(1);

/** Every group of choices, with what is chosen now beside its name. */
export function Controls() {
  const recipe = useRecipe();
  const { brand, accent, radius, pill, type, density, shadow, motion, contrast } = recipe;
  const preset = useEditor((s) => s.presets.find((p) => same(p.recipe, recipe))?.title) ?? (same(recipe, DEFAULT_RECIPE) ? "Default" : "Your own");
  return (
    <section aria-label="Choices" className="editor-controls bg-background px-gutter">
      <Accordion defaultValue={["start"]}>
        <Row id="start" title="Start from" now={preset}>
          <Start />
        </Row>
        <Row
          id="colour"
          title="Colour"
          lock
          now={
            <span className="flex gap-1">
              <span className="sr-only">{accent ? `${brand} and ${accent}` : brand}</span>
              <Swatch css={brand} />
              {accent && <Swatch css={accent} />}
            </span>
          }
        >
          <Colour />
        </Row>
        <Row id="shape" title="Shape" lock now={pill ? `Round, ${radius} px` : `${radius} px`}>
          <Shape />
        </Row>
        <Row id="type" title="Type" lock now={type.heading ?? type.text ?? "System font"}>
          <Typeface />
        </Row>
        <Row id="space" title="Space" lock now={name(density)}>
          <Space />
        </Row>
        <Row id="depth" title="Depth" lock now={shadow === "none" ? "No shadow" : `${name(shadow)} shadow`}>
          <Depth />
        </Row>
        <Row id="movement" title="Movement" lock now={name(motion)}>
          <Movement />
        </Row>
        <Row id="contrast" title="Contrast" lock now={contrast === "high" ? "7:1" : "4.5:1"}>
          <Contrast />
        </Row>
      </Accordion>
    </section>
  );
}

type RowProps = { title: string; now: ReactNode; children: ReactNode } & ({ id: "start"; lock?: undefined } | { id: Group; lock: true });

function Row({ id, title, now, lock, children }: RowProps) {
  return (
    <AccordionItem value={id}>
      <div className="flex items-center gap-1">
        <div className="min-w-0 flex-1">
          <AccordionTrigger headingLevel={2} className="hover:no-underline">
            <span className="text-heading-sm">{title}</span>
            <span className="ms-auto truncate text-body-sm text-muted-foreground">{now}</span>
          </AccordionTrigger>
        </div>
        {lock && <LockButton group={id} title={title} />}
      </div>
      <AccordionPanel className="@container max-w-none text-foreground">
        <div className="flex flex-col gap-stack-lg pt-1 pb-stack-md">{children}</div>
      </AccordionPanel>
    </AccordionItem>
  );
}

function LockButton({ group, title }: { group: Group; title: string }) {
  const locked = useEditor((s) => s.locks.includes(group));
  const Icon = locked ? Lock : LockOpen;
  return (
    <button
      type="button"
      aria-pressed={locked}
      aria-label={`Keep ${title.toLowerCase()} when you shuffle`}
      onClick={() => toggleLock(group)}
      className="-me-2 grid size-control-sm shrink-0 cursor-pointer place-items-center rounded-control text-muted-foreground outline-none transition-control hover:bg-accent hover:text-accent-foreground focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid aria-pressed:text-link pointer-coarse:size-target-touch"
    >
      <Icon aria-hidden className="size-icon-sm" />
    </button>
  );
}

function Shape() {
  const { radius, pill } = useRecipe();
  return (
    <>
      <Corners />
      <Range label="Corners of cards" value={radius} min={0} max={24} step={1} unit="px" onChange={(next) => change({ radius: next }, "radius")} />
      <Field orientation="horizontal">
        <FieldText>
          <FieldLabel>Round buttons and fields</FieldLabel>
          <FieldDescription>Whatever the corners of cards are.</FieldDescription>
        </FieldText>
        <Switch checked={pill} onCheckedChange={(next) => change({ pill: next })} />
      </Field>
    </>
  );
}

function Space() {
  const { density } = useRecipe();
  return (
    <Choice
      label="Room around things"
      value={density}
      options={[
        ["compact", "Compact", DENSITIES.compact],
        ["comfortable", "Comfortable", DENSITIES.comfortable],
        ["spacious", "Spacious", DENSITIES.spacious],
      ]}
      onChange={(next) => change({ density: next })}
    />
  );
}

function Depth() {
  const { surfaces, border, shadow } = useRecipe();
  const lines = (next: Partial<Recipe["border"]>, step?: string) => change({ border: { ...border, ...next } }, step);
  return (
    <>
      <Choice
        label="Shadow"
        value={shadow}
        options={[
          ["none", "None", SHADOWS.none],
          ["soft", "Soft", SHADOWS.soft],
          ["crisp", "Crisp", SHADOWS.crisp],
          ["hard", "Hard", SHADOWS.hard],
        ]}
        onChange={(next) => change({ shadow: next })}
      />
      <Choice
        label="Lines"
        value={border.lines}
        options={[
          ["faint", "Faint", LINES.faint],
          ["normal", "Normal", LINES.normal],
          ["strong", "Strong", LINES.strong],
          ["ink", "Ink", LINES.ink],
        ]}
        onChange={(next) => lines({ lines: next })}
      />
      <Range label="Width of lines" value={border.width} min={1} max={4} step={0.5} unit="px" onChange={(width) => lines({ width }, "line width")} />
      <Choice
        label="Page behind the cards"
        value={surfaces}
        options={[
          ["flat", "Same", SURFACES.flat],
          ["layered", "Darker", SURFACES.layered],
          ["tinted", "Tinted", SURFACES.tinted],
        ]}
        onChange={(next) => change({ surfaces: next })}
      />
    </>
  );
}

function Movement() {
  const { motion } = useRecipe();
  return (
    <>
    <Choice
      label="How things open and close"
      value={motion}
      options={[
        ["none", "None", MOTIONS.none],
        ["calm", "Calm", MOTIONS.calm],
        ["quick", "Quick", MOTIONS.quick],
        ["springy", "Springy", MOTIONS.springy],
      ]}
      onChange={(next) => change({ motion: next })}
    />
    <Swing />
    </>
  );
}

function Contrast() {
  const { contrast } = useRecipe();
  return (
    <Choice
      label="Lowest contrast of text"
      value={contrast}
      options={[
        ["standard", "4.5:1, standard", CONTRASTS.standard],
        ["high", "7:1, high", CONTRASTS.high],
      ]}
      onChange={(next) => change({ contrast: next })}
    />
  );
}
