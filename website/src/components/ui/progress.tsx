"use client";

import { Progress as BaseProgress } from "@base-ui/react/progress";
import { type ComponentProps, useId } from "react";
import { cn } from "@/lib/trueline";

export type ProgressProps = Omit<ComponentProps<typeof BaseProgress.Root>, "className" | "children"> & {
  label: string;
  /** Shows only the bar. Screen readers still get the label. */
  labelHidden?: boolean;
  /** Replaces the percentage: "86 of 214". */
  valueText?: string;
  className?: string;
};

/** Pass `value={null}` when the end is not known. */
export function Progress({ label, labelHidden, valueText, className, ...props }: ProgressProps) {
  const id = useId();
  return (
    <BaseProgress.Root
      data-slot="progress"
      aria-labelledby={id}
      aria-valuetext={valueText}
      className={cn("flex w-full flex-col gap-stack-sm", className)}
      {...props}
    >
      <div className={labelHidden ? "sr-only" : "flex items-baseline justify-between gap-inline-md"}>
        <BaseProgress.Label id={id} data-slot="progress-label" className="min-w-0 text-label-md text-foreground wrap-break-word">
          {label}
        </BaseProgress.Label>
        <BaseProgress.Value data-slot="progress-value" className="shrink-0 text-body-sm text-muted-foreground tabular-nums">
          {valueText ? () => valueText : null}
        </BaseProgress.Value>
      </div>
      {/* Windows high contrast mode would paint the bar and its track the same. */}
      <BaseProgress.Track data-slot="progress-track" className="h-2 overflow-hidden rounded-full bg-muted forced-color-adjust-none">
        <BaseProgress.Indicator
          data-slot="progress-indicator"
          className="h-full rounded-full bg-marker transition-[width] duration-slow ease-standard data-indeterminate:w-full data-indeterminate:animate-pulse motion-reduce:data-indeterminate:animate-none motion-reduce:data-indeterminate:opacity-disabled"
        />
      </BaseProgress.Track>
    </BaseProgress.Root>
  );
}
