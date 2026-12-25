import type { CSSProperties } from "react";

/** How far one letter has slipped: height in em, turn in degrees, then weight and width of the typeface. */
type Slip = readonly [lift: number, turn: number, weight: number, width: number];

// Set by hand. Random numbers look random, and drift looks like many small decisions.
const SLIPS: readonly Slip[] = [
  [0.05, -3, 820, 88],
  [-0.03, 2, 430, 118],
  [0.07, 4, 640, 70],
  [-0.06, -2, 900, 104],
  [0.02, 5, 300, 96],
  [0.09, -4, 760, 64],
  [-0.05, 1, 560, 125],
  [0.03, -6, 880, 78],
  [-0.08, 3, 350, 110],
  [0.06, -1, 700, 92],
  [-0.02, 6, 480, 66],
];

export function slip(index: number): CSSProperties {
  const [lift, turn, weight, width] = SLIPS[(index * 7) % SLIPS.length]!;
  return { "--lift": `${lift}em`, "--turn": `${turn}deg`, "--weight": weight, "--width": width } as CSSProperties;
}
