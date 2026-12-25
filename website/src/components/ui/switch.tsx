"use client";

import { Switch as BaseSwitch } from "@base-ui/react/switch";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export type SwitchProps = Omit<ComponentProps<typeof BaseSwitch.Root>, "className"> & { className?: string };

export function Switch({ className, ...props }: SwitchProps) {
  return (
    <BaseSwitch.Root
      data-slot="switch"
      className={cn(
        "relative inline-flex h-icon-lg shrink-0 cursor-pointer rounded-full border border-thin border-input bg-field p-0.5",
        // Exactly two thumbs wide inside, so the thumb travels its own width at any size.
        "w-[calc(var(--spacing-icon-lg)*2-var(--border-width-thin)*2-var(--spacing))]",
        // Level with the first line of the label beside it.
        "my-[calc((1lh-var(--spacing-icon-lg))/2)] text-label-md",
        "transition-control after:absolute after:-inset-2 aria-invalid:border-danger",
        "data-checked:border-primary-border data-checked:bg-primary",
        "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
        "data-disabled:cursor-not-allowed data-disabled:opacity-disabled",
        className,
      )}
      {...props}
    >
      <BaseSwitch.Thumb
        data-slot="switch-thumb"
        // The border has the same colour as the fill. It keeps the thumb visible in Windows high contrast mode.
        // The fill ends where the border starts, because a colour that is see-through would show twice below it.
        className="aspect-square h-full rounded-full border border-input bg-input bg-clip-padding transition-overlay duration-fast data-checked:translate-x-full data-checked:border-primary-foreground data-checked:bg-primary-foreground rtl:data-checked:-translate-x-full"
      />
    </BaseSwitch.Root>
  );
}
