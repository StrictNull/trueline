"use client";

import { NumberField as BaseNumberField } from "@base-ui/react/number-field";
import { cva, type VariantProps } from "class-variance-authority";
import { Minus, Plus } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

const numberFieldVariants = cva(
  [
    "flex w-full overflow-hidden rounded-control border border-thin border-input bg-field font-regular text-foreground transition-control",
    "data-invalid:border-danger data-readonly:border-border data-readonly:bg-muted data-disabled:opacity-disabled",
    "outline-none has-[input:focus-visible]:outline-focus has-[input:focus-visible]:outline-offset-0 has-[input:focus-visible]:outline-ring has-[input:focus-visible]:outline-solid",
    "pointer-coarse:min-h-target-touch pointer-coarse:text-label-lg",
  ],
  {
    variants: {
      size: {
        sm: "h-control-sm text-label-sm *:data-[slot=number-field-input]:px-inset-sm [&_svg]:size-icon-sm",
        md: "h-control-md text-label-md *:data-[slot=number-field-input]:px-inset-md [&_svg]:size-icon-md",
        lg: "h-control-lg text-label-lg *:data-[slot=number-field-input]:px-inset-lg [&_svg]:size-icon-lg",
      },
    },
    defaultVariants: { size: "md" },
  },
);

const step =
  "grid aspect-square min-w-target-min shrink-0 cursor-pointer select-none place-items-center border-s-thin border-border bg-ghost text-muted-foreground transition-control not-data-disabled:hover:bg-accent not-data-disabled:hover:text-accent-foreground not-data-disabled:active:bg-accent-pressed not-data-disabled:active:text-accent-foreground data-disabled:cursor-not-allowed data-disabled:text-disabled-foreground data-readonly:hidden";

export type NumberFieldProps = Omit<ComponentProps<typeof BaseNumberField.Root>, "className" | "children"> &
  VariantProps<typeof numberFieldVariants> &
  Pick<ComponentProps<typeof BaseNumberField.Input>, "placeholder" | "aria-label"> & {
    decreaseLabel?: string;
    increaseLabel?: string;
    className?: string;
  };

export function NumberField({
  size,
  placeholder,
  "aria-label": label,
  decreaseLabel = "Decrease",
  increaseLabel = "Increase",
  className,
  inputRef,
  snapOnStep,
  ...props
}: NumberFieldProps) {
  return (
    <BaseNumberField.Root
      inputRef={(input) => {
        // `step` is how far the buttons go. Without this, a form also refuses every value in between, often without a word.
        if (input && !snapOnStep) input.step = "any";
        if (typeof inputRef === "function") inputRef(input);
        else if (inputRef) inputRef.current = input;
      }}
      snapOnStep={snapOnStep}
      data-slot="number-field"
      className={cn(numberFieldVariants({ size }), className)} {...props}>
      <BaseNumberField.Input
        data-slot="number-field-input"
        aria-label={label}
        placeholder={placeholder}
        // The frame shows the box and the focus, also in an app that gives every field its own.
        className="w-0 min-w-0 flex-1 border-0 bg-transparent py-0 text-inherit tabular-nums outline-none! placeholder:text-muted-foreground focus-visible:[box-shadow:none]! disabled:cursor-not-allowed"
      />
      <BaseNumberField.Decrement data-slot="number-field-step" aria-label={decreaseLabel} className={step}>
        <Minus aria-hidden />
      </BaseNumberField.Decrement>
      <BaseNumberField.Increment data-slot="number-field-step" aria-label={increaseLabel} className={step}>
        <Plus aria-hidden />
      </BaseNumberField.Increment>
    </BaseNumberField.Root>
  );
}
