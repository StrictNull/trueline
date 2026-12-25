"use client";

import type { CSSProperties, ReactNode } from "react";
import { Field, FieldLabel } from "@/components/ui/field";
import { Slider } from "@/components/ui/slider";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { cn } from "@/lib/trueline";

type ChoiceProps<T extends string> = {
  label: string;
  value: T;
  /** The value, its name, and a small drawing of what it does. */
  options: readonly (readonly [value: T, name: string, picture: ReactNode])[];
  onChange: (value: T) => void;
};

/** A few options, each with a drawing of what it does. */
export function Choice<T extends string>({ label, value, options, onChange }: ChoiceProps<T>) {
  return (
    <div className="flex flex-col gap-stack-sm">
      <span className="text-label-md">{label}</span>
      <ToggleGroup
        variant="segmented"
        aria-label={label}
        value={[value]}
        onValueChange={([next]) => next && onChange(next as T)}
        className="h-auto w-full"
      >
        {options.map(([name, title, picture]) => (
          <ToggleGroupItem key={name} value={name} className="h-auto min-w-0 flex-col px-1 py-2 text-label-sm [&_svg]:h-6 [&_svg]:w-10">
            <span aria-hidden className="grid h-6 place-items-center">
              {picture}
            </span>
            {title}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </div>
  );
}

type RangeProps = {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  format?: Intl.NumberFormatOptions;
  /** For units that number formats do not know, such as pixels. */
  unit?: string;
  onChange: (value: number) => void;
  className?: string;
  style?: CSSProperties;
};

/** Everything that is continuous. */
export function Range({ label, unit, onChange, className, style, ...props }: RangeProps) {
  return (
    <Field className={className} style={style}>
      <Slider onValueChange={(value) => onChange(value as number)} className={cn("gap-0", unit && "**:data-[slot=slider-value]:hidden")} {...props}>
        <FieldLabel>{label}</FieldLabel>
        {unit && (
          <span className="text-label-md font-regular text-muted-foreground tabular-nums">
            {props.value} {unit}
          </span>
        )}
      </Slider>
    </Field>
  );
}

export const PERCENT: Intl.NumberFormatOptions = { style: "percent" };
export const DEGREES: Intl.NumberFormatOptions = { style: "unit", unit: "degree", unitDisplay: "narrow" };
