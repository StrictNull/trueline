"use client";

import { type CSSProperties, useEffect, useState } from "react";
import { buttonVariants } from "@/components/ui/button";
import { cardVariants } from "@/components/ui/card";
import { type Preset, ask } from "@/lib/engine";
import { loadFont } from "@/lib/fonts";
import type { PreviewState } from "@/lib/preview";
import { cn } from "@/lib/trueline";
import { fontsOf, same } from "./recipe";
import { change, useEditor } from "./store";

export function Start() {
  const presets = useEditor((s) => s.presets);
  const theme = useEditor((s) => s.view.modes.theme);
  const recipe = useEditor((s) => s.recipe);
  const chosen = presets.find((p) => same(p.recipe, recipe));
  return (
    <div className="flex flex-col gap-stack-md">
      <ul className="grid grid-cols-2 gap-x-3 @lg:grid-cols-3 gap-y-stack-md">
        {presets.map((preset) => (
          <li key={preset.name}>
            <button
              type="button"
              aria-pressed={preset === chosen}
              onClick={() => change(preset.recipe)}
              className="editor-preset group flex w-full cursor-pointer flex-col gap-stack-sm rounded-sm text-start text-label-md outline-none focus-visible:outline-focus focus-visible:outline-offset-4 focus-visible:outline-ring focus-visible:outline-solid aria-pressed:text-link"
            >
              <Picture preset={preset} theme={theme} />
              {preset.title}
            </button>
          </li>
        ))}
        {presets.length === 0 && Array.from({ length: 6 }, (_, i) => <Waiting key={i} />)}
      </ul>
      <p className="min-h-[3lh] text-pretty text-body-sm text-muted-foreground">
        {chosen ? chosen.description : "Each one is a whole design. Pick the closest, and change what you like."}
      </p>
    </div>
  );
}

/** Keeps the place of a preset, so the controls below do not move when the engine is ready. */
function Waiting() {
  return (
    <li aria-hidden className="flex flex-col gap-stack-sm text-label-md">
      <span className="editor-picture rounded-control bg-muted" />
      <span className="invisible">Name</span>
    </li>
  );
}

/** The variables of one theme, to set on a part of the page. */
function variables(css: string, theme: PreviewState["theme"]): CSSProperties {
  const style: Record<string, string> = {};
  for (const [, root, body] of css.matchAll(/^(:root|\.dark) \{\n([^}]*)\}/gm)) {
    if (root === ".dark" && theme === "light") continue;
    for (const [, name, value] of body!.matchAll(/(--[\w-]+): (.*);/g)) style[name!] = value!;
  }
  return style;
}

/** A small piece of a page, made with the real components and the preset's own tokens. */
function Picture({ preset, theme }: { preset: Preset; theme: PreviewState["theme"] }) {
  const [css, setCss] = useState<string>();
  useEffect(() => {
    let wanted = true;
    fontsOf(preset.recipe).forEach((font) => void loadFont(font));
    ask("design", preset.code).then((design) => wanted && setCss(design.css), () => {});
    return () => void (wanted = false);
  }, [preset]);
  return (
    <span
      aria-hidden
      inert
      className={cn(
        "editor-picture block overflow-hidden rounded-control border border-thin border-border transition-control",
        "group-hover:border-border-strong group-aria-pressed:border-primary",
      )}
    >
      {css && (
        <span className="block h-full bg-background text-foreground" style={variables(css, theme)}>
          <span className="flex flex-col gap-stack-md p-4 font-sans">
            <span className="editor-picture-letters text-title-lg">Aa</span>
            <span className={cn(cardVariants(), "flex-row items-center justify-between px-inset-card")}>
              <span className="text-body-md whitespace-nowrap">12 June</span>
              <span className={buttonVariants()}>Buy</span>
            </span>
          </span>
        </span>
      )}
    </span>
  );
}
