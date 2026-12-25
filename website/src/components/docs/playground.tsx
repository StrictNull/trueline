"use client";

import { useEffect, useState } from "react";
import { PreviewFrame } from "@/components/preview/frame";
import { ModeSwitches } from "@/components/preview/modes";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { type Contract } from "@/lib/contracts";
import { camel, title } from "@/lib/names";
import { DEFAULT_PREVIEW, type PreviewState } from "@/lib/preview";

/** Overlays need room to open in. */
const HEIGHT: Record<string, number> = { overlays: 420, forms: 200 };

/** The component in a page of its own, with a control for every option in its contract. */
export function Playground({ contract }: { contract: Contract }) {
  const options = Object.entries(contract.props ?? {}).filter(([, prop]) => prop.values || prop.type === "boolean");
  const [state, setState] = useState<PreviewState>({
    ...DEFAULT_PREVIEW,
    props: Object.fromEntries(options.filter(([, p]) => p.default !== undefined).map(([name, p]) => [camel(name), p.default])),
  });
  useEffect(() => {
    if (document.documentElement.classList.contains("dark")) setState((s) => ({ ...s, theme: "dark" }));
  }, []);
  const set = (name: string, value: unknown) => setState((s) => ({ ...s, props: { ...s.props, [camel(name)]: value } }));

  return (
    <div className="overflow-hidden rounded-card border border-thin border-border">
      <div className="border-b-thin border-border bg-muted px-inset-md py-2">
        <ModeSwitches state={state} onChange={setState} />
      </div>
      <PreviewFrame show={contract.name} title={`${title(contract.name)}, live`} state={state} minHeight={HEIGHT[contract.category] ?? 180} />
      {options.length > 0 && (
        <div className="flex flex-wrap items-center gap-x-8 gap-y-stack-md border-t-thin border-border px-inset-card py-stack-md">
          {options.map(([name, prop]) => {
            const value = state.props?.[camel(name)];
            return prop.values ? (
              <div key={name} className="flex max-w-full flex-wrap items-center gap-inline-md">
                <span className="text-label-md">{title(name)}</span>
                <ToggleGroup
                  variant="segmented"
                  size="sm"
                  aria-label={title(name)}
                  // Many values go on to a second line on a phone.
                  className="max-sm:inline-flex max-sm:h-auto max-sm:flex-wrap"
                  value={[String(value)]}
                  onValueChange={([next]) => next && set(name, next)}
                >
                  {prop.values.map((v) => (
                    <ToggleGroupItem key={v} value={String(v)} className="max-sm:h-7">
                      {v}
                    </ToggleGroupItem>
                  ))}
                </ToggleGroup>
              </div>
            ) : (
              <label key={name} className="flex items-center gap-inline-md text-label-md">
                <Switch checked={value === true} onCheckedChange={(on) => set(name, on)} />
                {title(name)}
              </label>
            );
          })}
        </div>
      )}
    </div>
  );
}
