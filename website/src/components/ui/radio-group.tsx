"use client";

import { Radio as BaseRadio } from "@base-ui/react/radio";
import { RadioGroup as BaseRadioGroup } from "@base-ui/react/radio-group";
import { Circle } from "lucide-react";
import { type ComponentProps, type ReactNode, useId } from "react";
import { cn } from "@/lib/trueline";
import { FieldItem, FieldText } from "@/components/ui/field";

export type RadioGroupProps<TValue> = Omit<BaseRadioGroup.Props<TValue>, "className"> & { className?: string };

export function RadioGroup<TValue>({ name, className, ...props }: RadioGroupProps<TValue>) {
  // A browser only asks for an answer when the choices have a name. The one of the field around it goes first.
  const own = useId();
  return (
    <BaseRadioGroup
      data-slot="radio-group"
      name={name ?? (props.required ? own : undefined)}
      className={cn("flex w-full flex-col gap-3 py-1", className)}
      {...props}
    />
  );
}

export type RadioProps = Omit<ComponentProps<typeof BaseRadio.Root>, "className"> & { className?: string };

export function Radio({ className, ...props }: RadioProps) {
  return (
    <BaseRadio.Root
      data-slot="radio-group-control"
      className={cn(
        "relative inline-block size-icon-md shrink-0 cursor-pointer rounded-full border border-thin border-input bg-field p-1",
        // Level with the first line of the label beside it.
        "my-[calc((1lh-var(--spacing-icon-md))/2)] text-label-md",
        "transition-control after:absolute after:-inset-2 aria-invalid:border-danger",
        "data-checked:border-primary-border data-checked:bg-primary",
        "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
        "data-disabled:cursor-not-allowed data-disabled:opacity-disabled",
        className,
      )}
      {...props}
    >
      <BaseRadio.Indicator
        data-slot="radio-group-indicator"
        className="block size-full text-primary-foreground transition-overlay duration-fast data-starting-style:scale-50 data-starting-style:opacity-0"
      >
        <Circle aria-hidden strokeWidth={4} className="size-full fill-current" />
      </BaseRadio.Indicator>
    </BaseRadio.Root>
  );
}

export type RadioCardProps = Omit<RadioProps, "children"> & { children: ReactNode };

/** A choice that needs more than one line. The whole card can be pressed. */
export function RadioCard({ className, children, disabled, ...props }: RadioCardProps) {
  return (
    <FieldItem
      data-slot="radio-group-card"
      disabled={disabled}
      className={cn(
        "relative rounded-control border border-thin border-input bg-field p-inset-md text-foreground transition-control",
        "data-disabled:border-border not-data-disabled:hover:bg-muted has-data-checked:border-marker",
        "has-data-checked:bg-selected has-data-checked:text-selected-foreground has-data-checked:hover:bg-selected",
        "has-data-checked:**:data-[slot=field-description]:text-selected-foreground",
        // Only for the choice itself. A link in the text shows its own.
        "has-[[role=radio]:focus-visible]:outline-focus has-[[role=radio]:focus-visible]:outline-offset-2",
        "has-[[role=radio]:focus-visible]:outline-ring has-[[role=radio]:focus-visible]:outline-solid",
        // The label covers the card, so its name stays short and every part of the card works.
        "**:data-[slot=field-label]:font-medium **:data-[slot=field-label]:after:absolute **:data-[slot=field-label]:after:inset-0",
        "**:data-[slot=field-label]:cursor-pointer data-disabled:**:data-[slot=field-label]:cursor-not-allowed",
        // A link in the text lies above that.
        "[&_a]:relative [&_a]:z-1",
        className,
      )}
    >
      {/* The whole card shows the focus, also in an app that gives every control a ring of its own. */}
      <Radio className="focus-visible:[box-shadow:none]! focus-visible:outline-none!" {...props} />
      <FieldText>{children}</FieldText>
    </FieldItem>
  );
}
