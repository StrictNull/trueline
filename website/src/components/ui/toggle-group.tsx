"use client";

import { Toggle } from "@base-ui/react/toggle";
import { ToggleGroup as BaseToggleGroup } from "@base-ui/react/toggle-group";
import { type VariantProps, cva } from "class-variance-authority";
import { type ComponentProps, createContext, useContext } from "react";
import { cn } from "@/lib/trueline";

export const toggleGroupVariants = cva("w-fit max-w-full items-stretch", {
  variants: {
    variant: {
      // Goes on to a new line when there is no room, so each item has the height and not the group.
      separate: "inline-flex flex-wrap gap-1",
      // Every item is as wide as the widest one.
      segmented: "inline-grid auto-cols-fr grid-flow-col gap-0.5 rounded-control bg-muted p-0.5 pointer-coarse:min-h-target-touch",
    },
    size: { sm: "", md: "", lg: "" },
  },
  compoundVariants: [
    { variant: "segmented", size: "sm", className: "h-control-sm" },
    { variant: "segmented", size: "md", className: "h-control-md" },
    { variant: "segmented", size: "lg", className: "h-control-lg" },
  ],
  defaultVariants: { variant: "separate", size: "md" },
});

export const toggleGroupItemVariants = cva(
  [
    "inline-flex cursor-pointer select-none items-center justify-center gap-inline-sm whitespace-nowrap border border-thin transition-control",
    "border-ghost-border bg-ghost text-muted-foreground hover:bg-accent hover:text-accent-foreground active:bg-accent-pressed active:text-accent-foreground",
    // The border is what tells a chosen item apart without seeing the tint. High contrast mode gives every item one.
    "data-pressed:border-marker data-pressed:bg-selected data-pressed:text-selected-foreground forced-colors:data-pressed:border-thick",
    "outline-none focus-visible:z-1 focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
    "data-disabled:cursor-not-allowed data-disabled:opacity-disabled [&_svg]:shrink-0",
  ],
  {
    variants: {
      variant: {
        separate: "rounded-control pointer-coarse:min-h-target-touch",
        // Corners inside the track are tighter by the width of the gap around them.
        segmented: "rounded-[calc(var(--radius-control)-var(--spacing)*0.5)]",
      },
      size: {
        sm: "min-w-control-sm px-inset-sm text-label-sm [&_svg]:size-icon-sm",
        md: "min-w-control-md px-inset-sm text-label-md [&_svg]:size-icon-md",
        lg: "min-w-control-lg px-inset-md text-label-lg [&_svg]:size-icon-lg",
      },
    },
    compoundVariants: [
      { variant: "separate", size: "sm", className: "h-control-sm" },
      { variant: "separate", size: "md", className: "h-control-md" },
      { variant: "separate", size: "lg", className: "h-control-lg" },
    ],
    defaultVariants: { variant: "separate", size: "md" },
  },
);

type Look = VariantProps<typeof toggleGroupVariants>;
const LookContext = createContext<Look>({});

export type ToggleGroupProps = Omit<ComponentProps<typeof BaseToggleGroup>, "className" | "orientation"> &
  Look & { className?: string };

/** Give it an `aria-label` that says what you choose. */
export function ToggleGroup({ variant, size, multiple, onValueChange, className, ...props }: ToggleGroupProps) {
  return (
    <LookContext.Provider value={{ variant, size }}>
      <BaseToggleGroup
        data-slot="toggle-group"
        multiple={multiple}
        onValueChange={(value, details) => {
          // A segmented control always has an answer, so pressing the chosen item keeps it.
          if (variant === "segmented" && !multiple && value.length === 0) details.cancel();
          else onValueChange?.(value, details);
        }}
        className={cn(toggleGroupVariants({ variant, size }), className)}
        {...props}
      />
    </LookContext.Provider>
  );
}

export type ToggleGroupItemProps = Omit<ComponentProps<typeof Toggle>, "className"> & { value: string; className?: string };

/** An item with only an icon needs an `aria-label`. */
export function ToggleGroupItem({ className, ...props }: ToggleGroupItemProps) {
  return <Toggle data-slot="toggle-group-item" className={cn(toggleGroupItemVariants(useContext(LookContext)), className)} {...props} />;
}
