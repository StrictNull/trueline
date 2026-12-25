"use client";

import { Slider as BaseSlider } from "@base-ui/react/slider";
import type { ReactNode } from "react";
import { cn } from "@/lib/trueline";

export type SliderProps = Omit<BaseSlider.Root.Props<number | readonly number[]>, "className" | "children"> & {
  /** What each handle sets. Needed when there are two. */
  handleNames?: string[];
  /** The label, which shares a line with the value. */
  children?: ReactNode;
  className?: string;
};

/** Give it a list of two values to get two handles. */
export function Slider({ handleNames = ["Minimum", "Maximum"], children, className, ...props }: SliderProps) {
  const values = props.value ?? props.defaultValue;
  const isRange = Array.isArray(values);
  return (
    <BaseSlider.Root
      data-slot="slider"
      thumbAlignment="edge"
      className={cn("flex w-full flex-col gap-stack-sm", className)}
      {...props}
    >
      <div className="flex justify-between gap-inline-md">
        {children}
        <BaseSlider.Value data-slot="slider-value" className="ms-auto text-label-md font-regular text-muted-foreground tabular-nums" />
      </div>
      <BaseSlider.Control
        data-slot="slider-control"
        className="flex h-target-min cursor-pointer touch-none select-none items-center data-disabled:cursor-not-allowed data-disabled:opacity-disabled pointer-coarse:h-target-touch"
      >
        <BaseSlider.Track data-slot="slider-track" className="h-2 w-full rounded-full border border-thin border-border bg-muted">
          {/* Base UI makes it as tall as the track with its border, so it would stick out. */}
          <BaseSlider.Indicator data-slot="slider-range" className="h-full! rounded-full bg-marker" />
          {(isRange ? values : [values]).map((_, index) => (
            <BaseSlider.Thumb
              key={index}
              index={index}
              data-slot="slider-handle"
              aria-label={isRange ? handleNames[index] : undefined}
              className="size-icon-lg rounded-full border border-thick border-marker bg-field shadow-raised transition-control has-focus-visible:outline-focus has-focus-visible:outline-offset-2 has-focus-visible:outline-ring has-focus-visible:outline-solid"
            />
          ))}
        </BaseSlider.Track>
      </BaseSlider.Control>
    </BaseSlider.Root>
  );
}
