import type { ReactNode } from "react";
import { cn } from "@/lib/trueline";
import type { Recipe } from "./recipe";

/** Drawings of what an option does, in the colour of the text around them. */
function Drawing({ children }: { children: ReactNode }) {
  return (
    <svg viewBox="0 0 40 24" fill="none" stroke="currentColor" strokeWidth="1.5">
      {children}
    </svg>
  );
}

const card = <rect x="10" y="5" width="20" height="14" rx="2" className="fill-background" />;

export const SURFACES: Record<Recipe["surfaces"], ReactNode> = {
  flat: (
    <Drawing>
      <rect x="1" y="1" width="38" height="22" rx="2" className="fill-background" />
      {card}
    </Drawing>
  ),
  layered: (
    <Drawing>
      <rect x="1" y="1" width="38" height="22" rx="2" className="fill-border" />
      {card}
    </Drawing>
  ),
  tinted: (
    <Drawing>
      <rect x="1" y="1" width="38" height="22" rx="2" className="fill-selection" />
      {card}
    </Drawing>
  ),
};

const line = (look: string) => (
  <Drawing>
    <path d="M4 7h32M4 17h32" className={look} />
  </Drawing>
);
export const LINES: Record<Recipe["border"]["lines"], ReactNode> = {
  faint: line("opacity-20"),
  normal: line("opacity-40"),
  strong: line("opacity-70"),
  ink: line("stroke-foreground"),
};

const SHADOW_LOOKS = { none: "", soft: "editor-shadow-soft", crisp: "editor-shadow-crisp", hard: "editor-shadow-hard" };
const shadow = (kind: Recipe["shadow"]) => <span className={cn("h-4 w-7 rounded-sm border border-thin border-current bg-background", SHADOW_LOOKS[kind])} />;
export const SHADOWS: Record<Recipe["shadow"], ReactNode> = {
  none: shadow("none"),
  soft: shadow("soft"),
  crisp: shadow("crisp"),
  hard: shadow("hard"),
};

const rows = (gap: number) => (
  <Drawing>
    {[-1, 0, 1].map((n) => (
      <path key={n} d={`M8 ${12 + n * gap}h24`} />
    ))}
  </Drawing>
);
export const DENSITIES: Record<Recipe["density"], ReactNode> = { compact: rows(3.5), comfortable: rows(6), spacious: rows(9) };

/** How far something has moved, over time. The dashed line is where it has to end. */
const curve = (path: string) => (
  <Drawing>
    <path d="M4 6h32" strokeDasharray="2 3" className="opacity-40" />
    <path d={path} />
  </Drawing>
);
export const MOTIONS: Record<Recipe["motion"], ReactNode> = {
  none: curve("M4 21V6h32"),
  calm: curve("M4 21C10 21 12 6 36 6"),
  quick: curve("M4 21C5 8 9 6 16 6H36"),
  springy: curve("M4 21C8 21 9 1 15 1S20 8 24 8 29 6 36 6"),
};

export const ACTIONS = (brand: string): Record<Recipe["main-action"], ReactNode> => ({
  brand: <span className="h-4 w-9 rounded-sm" style={{ background: brand }} />,
  ink: <span className="h-4 w-9 rounded-sm bg-foreground" />,
});

export const CONTRASTS: Record<Recipe["contrast"], ReactNode> = {
  standard: <span className="text-heading-md text-muted-foreground">Aa</span>,
  high: <span className="text-heading-md text-foreground">Aa</span>,
};
