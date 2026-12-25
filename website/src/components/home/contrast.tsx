"use client";

import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Field, FieldLabel } from "@/components/ui/field";
import { Switch } from "@/components/ui/switch";
import pairs from "@/data/contrast.json";
import { useLook } from "@/lib/look";
import { cn } from "@/lib/trueline";
import { useMeasured, useMoreContrast } from "./measure";

type Mode = keyof (typeof pairs)[number]["ratio"];

/** `action.primary.fg on bg-hover`: the group is only written once. */
function describe({ foreground, background }: (typeof pairs)[number]) {
  const short = (path: string) => path.replace(/^color\.(surface\.|text\.)?/, "");
  const group = foreground.slice(0, foreground.lastIndexOf(".") + 1);
  return `${short(foreground)} on ${background.startsWith(group) ? background.slice(group.length) : short(background)}`;
}

/** On a phone the rest comes when asked for. */
const FIRST = 16;

/** Every pair of colours that meet, in the real colours, with the measured contrast. Laid out like a paint chart. */
export function Contrast() {
  const [dark, setDark] = useState(false);
  const [chosen, setChosen] = useState(false);
  // The colours follow the device as well, so the numbers have to.
  const asked = useMoreContrast();
  const more = asked || chosen;
  const [all, setAll] = useState(false);
  const mode: Mode = `${dark ? "dark" : "light"}-${more ? "more" : "standard"}`;
  const chart = useRef<HTMLUListElement>(null);
  const measured = useMeasured(chart, pairs, useLook()?.name, mode);
  const ratios = measured ?? pairs.map((p) => p.ratio[mode]);
  const lowest = Math.min(...ratios.filter((_, i) => pairs[i]!.min === 4.5));

  // Starts in the theme of the page, which the server cannot know.
  useEffect(() => setDark(document.documentElement.classList.contains("dark")), []);

  return (
    <section className="bg-muted py-section">
      <div className="mx-auto max-w-wide px-gutter">
        <div className="grid gap-x-16 gap-y-stack-lg lg:grid-cols-[1.35fr_1fr]">
          <h2 className="max-w-[15ch] text-balance text-display-md">Readable in every mode, and measured</h2>
          <div className="flex flex-col items-start justify-end gap-stack-lg">
            <p className="max-w-reading text-pretty text-body-lg text-muted-foreground">
              Whenever a token changes, all {pairs.length} pairs of colours that meet are measured again: light and dark, normal and more
              contrast. If one falls short, the check stops and shows the nearest colour that works.
            </p>
            <div className="flex flex-wrap items-center gap-x-gutter gap-y-stack-md">
              <Field orientation="horizontal" className="w-auto">
                <Switch aria-label="Dark" checked={dark} onCheckedChange={setDark} />
                <FieldLabel>Dark</FieldLabel>
              </Field>
              {asked ? (
                <p className="text-label-md">More contrast, as your device asks</p>
              ) : (
                <Field orientation="horizontal" className="w-auto">
                  <Switch aria-label="More contrast" checked={chosen} onCheckedChange={setChosen} />
                  <FieldLabel>More contrast</FieldLabel>
                </Field>
              )}
              <p role="status" className="text-label-md tabular-nums">
                Lowest for text: {lowest.toFixed(1)} to 1
              </p>
            </div>
          </div>
        </div>
      </div>
      <ul
        ref={chart}
        data-contrast={more ? "more" : undefined}
        className={cn(
          // The colours are the content here, so Windows high contrast mode leaves them alone.
          "mt-16 grid grid-cols-2 gap-px border-y-thin border-border bg-border forced-color-adjust-none sm:grid-cols-4 lg:grid-cols-7",
          dark ? "dark" : "light",
        )}
      >
        {pairs.map((pair, i) => (
          <Tile
            key={pair.foreground + pair.background}
            pair={pair}
            ratio={ratios[i]!}
            className={i >= FIRST && !all ? "max-sm:hidden" : undefined}
          />
        ))}
        <li
          className={cn(
            // On narrower screens it takes the last two places, so the chart ends in a full row.
            "flex flex-col justify-end bg-background p-3 text-caption-md text-foreground max-lg:col-span-2 lg:aspect-[1.7]",
            !all && "max-sm:hidden",
          )}
        >
          Letters need 4.5 to 1. Edges and marks need 3 to 1.
        </li>
      </ul>
      {!all && (
        <div className="px-gutter pt-stack-lg sm:hidden">
          <Button variant="secondary" onClick={() => setAll(true)}>
            Show all {pairs.length} pairs
          </Button>
        </div>
      )}
    </section>
  );
}

function Tile({ pair, ratio, className }: { pair: (typeof pairs)[number]; ratio: number; className?: string }) {
  const text = pair.min === 4.5;
  const [ink, paper] = [`var(${pair.color})`, `var(${pair.on})`];
  return (
    // Some colours are see-through and always have the page behind them, never the lines of the chart.
    <li className={cn("grid aspect-[1.7] min-w-0 bg-background", className)}>
      <div
        className="flex min-w-0 flex-col justify-between gap-2 p-3 text-foreground transition-control"
        style={{ backgroundColor: paper, color: text ? ink : undefined }}
      >
        <span className="flex items-start justify-between gap-2">
          {text ? (
            <span aria-hidden className="font-heading text-title-lg leading-none">
              Aa
            </span>
          ) : (
            <span aria-hidden className="size-8 rounded-full border border-thick" style={{ borderColor: ink }} />
          )}
          <span className="text-label-md tabular-nums">{ratio.toFixed(1)}</span>
        </span>
        <span className="text-balance text-caption-md wrap-break-word">{describe(pair)}</span>
      </div>
    </li>
  );
}
