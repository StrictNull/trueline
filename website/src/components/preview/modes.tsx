"use client";

import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import type { PreviewState } from "@/lib/preview";
import { cn } from "@/lib/trueline";

/** The modes that people switch on, and what each one sets. */
const MODES = [
  ["dark", "Dark", "theme", "dark", "light"],
  ["more", "More contrast", "contrast", "more", "standard"],
  ["compact", "Compact", "density", "compact", "comfortable"],
  ["rtl", "Right to left", "dir", "rtl", "ltr"],
] as const;

type Props = { state: PreviewState; onChange: (state: PreviewState) => void; className?: string };

export function ModeSwitches({ state, onChange, className }: Props) {
  return (
    <ToggleGroup
      multiple
      size="sm"
      aria-label="Modes of the preview"
      value={MODES.filter(([, , key, on]) => state[key] === on).map(([name]) => name)}
      onValueChange={(value) =>
        onChange({ ...state, ...Object.fromEntries(MODES.map(([name, , key, on, off]) => [key, value.includes(name) ? on : off])) })
      }
      className={cn("flex-wrap", className)}
    >
      {MODES.map(([name, label]) => (
        <ToggleGroupItem key={name} value={name}>
          {label}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}
