"use client";

import { Checkbox as BaseCheckbox } from "@base-ui/react/checkbox";
import { CheckboxGroup as BaseCheckboxGroup } from "@base-ui/react/checkbox-group";
import { Check, Minus } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export type CheckboxProps = Omit<ComponentProps<typeof BaseCheckbox.Root>, "className"> & { className?: string };

export function Checkbox({ className, ...props }: CheckboxProps) {
  return (
    <BaseCheckbox.Root
      data-slot="checkbox"
      className={cn(
        "relative grid size-icon-md shrink-0 cursor-pointer place-items-center border border-thin border-input bg-field",
        // Level with the first line of the label beside it.
        "my-[calc((1lh-var(--spacing-icon-md))/2)] text-label-md",
        // Never round, or it would look like a radio button.
        "rounded-[calc(min(var(--radius-sm),var(--spacing)))]",
        "transition-control after:absolute after:-inset-2 aria-invalid:border-danger",
        "data-checked:border-primary-border data-checked:bg-primary data-indeterminate:border-primary-border data-indeterminate:bg-primary",
        "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
        "data-disabled:cursor-not-allowed data-disabled:opacity-disabled",
        className,
      )}
      {...props}
    >
      <BaseCheckbox.Indicator
        data-slot="checkbox-indicator"
        className="text-primary-foreground transition-overlay duration-fast data-ending-style:opacity-0 data-starting-style:scale-50 data-starting-style:opacity-0"
        render={(indicator, { indeterminate }) => (
          <span {...indicator}>
            {indeterminate ? (
              <Minus aria-hidden strokeWidth={3} className="size-icon-sm" />
            ) : (
              <Check aria-hidden strokeWidth={3} className="size-icon-sm" />
            )}
          </span>
        )}
      />
    </BaseCheckbox.Root>
  );
}

export type CheckboxGroupProps = Omit<ComponentProps<typeof BaseCheckboxGroup>, "className"> & { className?: string };

/** Several checkboxes with one shared label. */
export function CheckboxGroup({ className, ...props }: CheckboxGroupProps) {
  return <BaseCheckboxGroup data-slot="checkbox-group" className={cn("flex flex-col gap-3 py-1", className)} {...props} />;
}
