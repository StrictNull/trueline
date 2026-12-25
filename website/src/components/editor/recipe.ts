import type { Recipe } from "@/lib/engine";

export type { Recipe };

/** What the engine uses for every choice that is left out. Here too, so the controls do not wait for it. */
export const DEFAULT_RECIPE: Recipe = {
  brand: "oklch(0.46 0.175 262)",
  accent: null,
  neutral: { hue: null, strength: 0 },
  "main-action": "brand",
  surfaces: "flat",
  radius: 14,
  pill: false,
  density: "comfortable",
  type: { base: 16, ratio: 1.25, text: "Inter", heading: null, code: null, weight: 600 },
  border: { width: 1, lines: "normal" },
  shadow: "soft",
  motion: "quick",
  contrast: "standard",
};

/** The choices, grouped the way people talk about a design. A lock keeps a whole group. */
export const GROUPS = {
  colour: ["brand", "accent", "neutral", "main-action"],
  shape: ["radius", "pill"],
  type: ["type"],
  space: ["density"],
  depth: ["surfaces", "border", "shadow"],
  movement: ["motion"],
  contrast: ["contrast"],
} as const satisfies Record<string, readonly (keyof Recipe)[]>;
export type Group = keyof typeof GROUPS;

export const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

export const fontsOf = ({ type }: Recipe) => [type.text, type.heading, type.code].filter((name) => name !== null);
