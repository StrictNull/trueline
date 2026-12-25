"use client";

import { Field } from "@base-ui/react/field";
import { Input as BaseInput } from "@base-ui/react/input";
import { cva, type VariantProps } from "class-variance-authority";
import { type ComponentProps, createContext, useCallback, useContext, useState } from "react";
import { cn } from "@/lib/trueline";

const inputVariants = cva(
  [
    "w-full min-w-0 rounded-control border border-thin border-input bg-field font-regular text-foreground transition-control",
    "placeholder:text-muted-foreground enabled:read-only:border-border enabled:read-only:bg-muted aria-invalid:border-danger",
    "outline-none focus-visible:outline-focus focus-visible:outline-offset-0 focus-visible:outline-ring focus-visible:outline-solid",
    "disabled:cursor-not-allowed disabled:opacity-disabled",
    // Phones zoom in on a field with smaller text.
    "pointer-coarse:min-h-target-touch pointer-coarse:text-label-lg",
  ],
  {
    variants: {
      size: {
        sm: "h-control-sm px-inset-sm text-label-sm",
        md: "h-control-md px-inset-md text-label-md",
        lg: "h-control-lg px-inset-lg text-label-lg",
      },
    },
    defaultVariants: { size: "md" },
  },
);

const InGroup = createContext(false);

export type InputProps = Omit<ComponentProps<typeof BaseInput>, "className" | "size"> &
  VariantProps<typeof inputVariants> & { className?: string };

export function Input({ size, className, ref, ...props }: InputProps) {
  const [inGroup, setInGroup] = useState(useContext(InGroup));
  // A popover that opens from a button in a group is in that group for React, and somewhere else on the page.
  const attach = useCallback(
    (input: HTMLInputElement | null) => {
      if (input) setInGroup(input.closest("[data-input-group]") !== null);
      if (typeof ref === "function") return ref(input);
      if (ref) ref.current = input;
    },
    [ref],
  );
  return (
    <BaseInput
      ref={attach}
      data-slot="input"
      className={cn(
        // The group shows the box and the focus, also in an app that gives every field its own.
        inGroup
          ? "h-full w-0 min-w-0 flex-1 border-0 bg-transparent p-0 text-inherit outline-none! placeholder:text-muted-foreground focus-visible:[box-shadow:none]! disabled:cursor-not-allowed"
          : inputVariants({ size }),
        className,
      )}
      {...props}
    />
  );
}

const groupVariants = cva(
  [
    "flex w-full cursor-text items-center gap-inline-sm rounded-control border border-thin border-input bg-field font-regular text-foreground",
    "transition-control has-[input:enabled:read-only]:border-border has-[input:enabled:read-only]:bg-muted has-aria-invalid:border-danger",
    "outline-none has-[input:focus-visible]:outline-focus has-[input:focus-visible]:outline-offset-0 has-[input:focus-visible]:outline-ring has-[input:focus-visible]:outline-solid",
    "has-[input:disabled]:cursor-not-allowed has-[input:disabled]:opacity-disabled",
    "pointer-coarse:min-h-target-touch pointer-coarse:text-label-lg",
    // A button inside sits one step from the edge, with corners that follow the outer ones.
    "*:data-[slot=button]:rounded-[calc(var(--radius-control)-var(--spacing))] pointer-coarse:*:data-[slot=button]:min-h-0",
    // On a touch screen it can be pressed over the full height of the box.
    "pointer-coarse:*:data-[slot=button]:before:absolute pointer-coarse:*:data-[slot=button]:before:inset-x-0 pointer-coarse:*:data-[slot=button]:before:top-1/2",
    "pointer-coarse:*:data-[slot=button]:before:h-target-touch pointer-coarse:*:data-[slot=button]:before:-translate-y-1/2",
    "has-[>[data-slot=button]:first-child]:ps-1 has-[>[data-slot=button]:last-child]:pe-1",
  ],
  {
    variants: {
      size: {
        sm: "h-control-sm px-inset-sm text-label-sm",
        md: "h-control-md px-inset-md text-label-md",
        lg: "h-control-lg px-inset-lg text-label-lg",
      },
    },
    defaultVariants: { size: "md" },
  },
);

export type InputGroupProps = ComponentProps<"div"> & VariantProps<typeof groupVariants>;

/** One box around an input and its icon, unit or button. */
export function InputGroup({ size, className, ...props }: InputGroupProps) {
  return (
    <InGroup value={true}>
      <div
        data-slot="input-group"
        className={cn(groupVariants({ size }), className)}
        // Pressing the icon or the unit puts the cursor in the input, as if it were all one field.
        onMouseDown={(event) => {
          const target = event.target as Element;
          // React also sends what happens in a popover that opens from here.
          if (!event.currentTarget.contains(target) || target.closest("input, button, a")) return;
          event.preventDefault();
          event.currentTarget.querySelector("input")?.focus();
        }}
        {...props}
        // An app can give it another `data-slot`, and a group of shadcn has the same one.
        data-input-group=""
      />
    </InGroup>
  );
}

export type InputIconProps = ComponentProps<"span">;

/** Repeats what the label says, so screen readers skip it. */
export function InputIcon({ className, ...props }: InputIconProps) {
  return (
    <span
      aria-hidden
      data-slot="input-icon"
      className={cn("shrink-0 text-muted-foreground [&_svg]:size-icon-md", className)}
      {...props}
    />
  );
}

export type InputUnitProps = Omit<ComponentProps<typeof Field.Description>, "className"> & { className?: string };

/** A currency or a unit. Screen readers read it as part of the description. */
export function InputUnit({ className, ...props }: InputUnitProps) {
  return (
    <Field.Description
      render={<span />}
      data-slot="input-unit"
      className={cn("shrink-0 select-none text-muted-foreground", className)}
      {...props}
    />
  );
}
