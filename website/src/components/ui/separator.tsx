"use client";

import { Separator as BaseSeparator } from "@base-ui/react/separator";
import { type VariantProps, cva } from "class-variance-authority";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export const separatorVariants = cva("shrink-0 border-border", {
  variants: {
    orientation: {
      horizontal: "w-full border-t-thin",
      vertical: "self-stretch border-s-thin",
    },
  },
  defaultVariants: { orientation: "horizontal" },
});

export type SeparatorProps = Omit<ComponentProps<typeof BaseSeparator>, "className" | "orientation"> &
  VariantProps<typeof separatorVariants> & { className?: string };

/** A vertical separator is as tall as the row it stands in. */
export function Separator({ orientation, className, ...props }: SeparatorProps) {
  return (
    <BaseSeparator
      data-slot="separator"
      orientation={orientation ?? undefined}
      className={cn(separatorVariants({ orientation }), className)}
      {...props}
    />
  );
}
