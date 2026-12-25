"use client";

import { Field } from "@base-ui/react/field";
import type { CSSProperties, ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export type TextareaProps = ComponentProps<"textarea">;

/** Starts at `rows` lines and grows with the text. */
export function Textarea({ rows = 3, className, style, ...props }: TextareaProps) {
  return (
    <Field.Control
      data-slot="textarea"
      className={cn(
        "block w-full min-w-0 field-sizing-content resize-y supports-[field-sizing:content]:resize-none rounded-control border border-thin border-input bg-field px-inset-md text-body-sm text-foreground",
        // The first line stands where the text of an input stands, and one row is as tall as an input.
        "min-h-[calc(var(--spacing-control-md)+(var(--rows)-1)*1lh)] py-[calc((var(--spacing-control-md)-1lh)/2-var(--border-width-thin))]",
        "pointer-coarse:min-h-[max(var(--spacing-target-touch),calc(var(--spacing-control-md)+(var(--rows)-1)*1lh))]",
        "transition-control placeholder:text-muted-foreground enabled:read-only:border-border enabled:read-only:bg-muted aria-invalid:border-danger",
        "outline-none focus-visible:outline-focus focus-visible:outline-offset-0 focus-visible:outline-ring focus-visible:outline-solid",
        "disabled:cursor-not-allowed disabled:opacity-disabled pointer-coarse:text-body-md",
        className,
      )}
      render={<textarea rows={rows} style={{ "--rows": rows, ...style } as CSSProperties} {...props} />}
    />
  );
}
