import { read, write } from "./oklch";
import { GROUPS, type Group, type Recipe, same } from "./recipe";
import { current, deal } from "./store";

type Range = readonly [number, number];
type Voice = readonly [heading: string | null, text: string, code: string | null];

/** Choices that belong together. A sound design takes all of its parts from one of these. */
type Character = {
  radius: Range;
  pill: number;
  density: Recipe["density"][];
  ratio: Range;
  weight: number[];
  voices: Voice[];
  tone: ("deep" | "vivid" | "bright")[];
  tint: Range;
  action: Recipe["main-action"][];
  accent: number;
  surfaces: Recipe["surfaces"][];
  lines: Recipe["border"]["lines"][];
  width: number[];
  shadow: Recipe["shadow"][];
  motion: Recipe["motion"][];
};

const CHARACTERS: Character[] = [
  // Strict: for tools.
  {
    radius: [0, 7], pill: 0, density: ["compact", "comfortable"], ratio: [1.18, 1.25], weight: [500, 600], tone: ["deep", "vivid"], tint: [0, 0.4],
    voices: [[null, "Inter", null], [null, "Geist", "Geist Mono"], ["Archivo", "Inter", "JetBrains Mono"], [null, "Source Sans 3", null], ["Space Grotesk", "Inter", "Space Mono"]],
    action: ["brand", "ink"], accent: 0.2, surfaces: ["flat", "layered"], lines: ["normal", "strong"], width: [1], shadow: ["none", "crisp", "soft"], motion: ["quick", "none"],
  },
  // Soft: for the sofa.
  {
    radius: [16, 24], pill: 0.6, density: ["comfortable", "spacious"], ratio: [1.22, 1.3], weight: [600, 700], tone: ["vivid", "bright"], tint: [0.3, 0.8],
    voices: [[null, "Nunito", null], ["Bricolage Grotesque", "Nunito", null], ["Unbounded", "Nunito", null], ["Fraunces", "Nunito", null], [null, "Atkinson Hyperlegible Next", null]],
    action: ["brand"], accent: 0.6, surfaces: ["tinted", "layered"], lines: ["faint", "normal"], width: [1], shadow: ["soft", "soft", "none"], motion: ["springy", "calm"],
  },
  // Printed: for reading.
  {
    radius: [0, 4], pill: 0, density: ["spacious"], ratio: [1.3, 1.42], weight: [400, 500, 600], tone: ["deep"], tint: [0.25, 0.7],
    voices: [["Newsreader", "Source Sans 3", null], ["Playfair Display", "Source Sans 3", null], ["Fraunces", "Inter", null], [null, "Newsreader", null], ["Bitter", "Source Sans 3", null], ["Oswald", "Newsreader", null]],
    action: ["ink", "brand"], accent: 0.2, surfaces: ["flat", "tinted"], lines: ["strong", "normal"], width: [1], shadow: ["none"], motion: ["calm"],
  },
  // Loud: to be remembered.
  {
    radius: [0, 14], pill: 0.2, density: ["comfortable", "spacious"], ratio: [1.3, 1.45], weight: [700, 800], tone: ["bright", "vivid"], tint: [0, 0.4],
    voices: [["Bricolage Grotesque", "Space Grotesk", "Space Mono"], ["Unbounded", "Geist", "Geist Mono"], ["Oswald", "Archivo", null], ["Space Mono", "Space Grotesk", "Space Mono"], ["Archivo", "Archivo", "JetBrains Mono"]],
    action: ["brand"], accent: 0.8, surfaces: ["flat", "tinted"], lines: ["ink"], width: [1.5, 2, 2.5], shadow: ["hard"], motion: ["quick", "springy"],
  },
  // Technical: for people who read logs.
  {
    radius: [2, 9], pill: 0, density: ["compact"], ratio: [1.18, 1.25], weight: [500, 600], tone: ["bright", "vivid"], tint: [0.3, 0.8],
    voices: [["Geist Mono", "Geist", "Geist Mono"], ["JetBrains Mono", "Inter", "JetBrains Mono"], ["Space Mono", "Space Grotesk", "Space Mono"]],
    action: ["brand"], accent: 0.3, surfaces: ["flat", "layered"], lines: ["normal", "strong"], width: [1], shadow: ["none", "crisp"], motion: ["quick"],
  },
];

const TONES = {
  deep: { l: [0.37, 0.5], c: [0.09, 0.19] },
  vivid: { l: [0.54, 0.66], c: [0.16, 0.26] },
  bright: { l: [0.78, 0.89], c: [0.13, 0.2] },
} as const satisfies Record<string, { l: Range; c: Range }>;

const BASE = { compact: 15, comfortable: 16, spacious: 17 };

const between = ([low, high]: Range) => low + Math.random() * (high - low);
const one = <T>(list: readonly T[]) => list[Math.floor(Math.random() * list.length)]!;
const chance = (share: number) => Math.random() < share;
const round = (value: number, step: number) => +(Math.round(value / step) * step).toFixed(3);

function colour(tone: keyof typeof TONES, hue: number) {
  // Between orange and green, darker colours look like mud.
  const kind = TONES[hue > 65 && hue < 125 ? "bright" : tone];
  return write({ l: between(kind.l), c: between(kind.c), h: hue });
}

function invent(): Recipe {
  const like = one(CHARACTERS);
  // Far enough from the last one to look new.
  const hue = (read(current().recipe.brand).h + between([55, 305])) % 360;
  const [heading, text, code] = one(like.voices);
  const density = one(like.density);
  return {
    brand: colour(one(like.tone), hue),
    accent: chance(like.accent) ? colour("vivid", (hue + between([120, 220])) % 360) : null,
    neutral: { hue: chance(0.6) ? null : Math.round(one([between([60, 95]), between([225, 285])])), strength: round(between(like.tint), 0.05) },
    "main-action": one(like.action),
    surfaces: one(like.surfaces),
    radius: Math.round(between(like.radius)),
    pill: chance(like.pill),
    density,
    type: { base: BASE[density], ratio: round(between(like.ratio), 0.01), text, heading, code, weight: one(like.weight) },
    border: { width: one(like.width), lines: one(like.lines) },
    shadow: one(like.shadow),
    motion: one(like.motion),
    contrast: chance(0.15) ? "high" : "standard",
  };
}

/** A new design with one press. Groups that are locked stay as they are. */
export function shuffle() {
  const { recipe, locks } = current();
  const next = invent();
  for (const group of locks) {
    for (const part of GROUPS[group as Group]) Object.assign(next, { [part]: recipe[part] });
  }
  if (!same(next, recipe)) deal(next);
}
