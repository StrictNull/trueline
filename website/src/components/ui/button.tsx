"use client";

import { Button as BaseButton } from "@base-ui/react/button";
import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { type VariantProps, cva } from "class-variance-authority";
import { LoaderCircle } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export const buttonVariants = cva(
  [
    "relative inline-flex shrink-0 cursor-pointer select-none items-center justify-center gap-inline-sm whitespace-nowrap",
    "rounded-control border border-thin transition-control pointer-coarse:min-h-target-touch",
    "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
    "data-disabled:cursor-not-allowed data-disabled:opacity-disabled [&_svg]:shrink-0",
  ],
  {
    variants: {
      variant: {
        primary: [
          "border-primary-border bg-primary text-primary-foreground hover:bg-primary-hover hover:text-primary-hover-foreground",
          "active:bg-primary-pressed active:text-primary-hover-foreground",
        ],
        secondary: [
          "border-secondary-border bg-secondary text-secondary-foreground hover:bg-secondary-hover hover:text-secondary-hover-foreground",
          "active:bg-secondary-pressed active:text-secondary-hover-foreground",
        ],
        ghost: [
          "border-ghost-border bg-ghost text-ghost-foreground hover:bg-accent hover:text-accent-foreground",
          "active:bg-accent-pressed active:text-accent-foreground",
        ],
        danger: [
          "border-destructive-border bg-destructive text-destructive-foreground hover:bg-destructive-hover hover:text-destructive-hover-foreground",
          "active:bg-destructive-pressed active:text-destructive-hover-foreground",
        ],
      },
      size: {
        sm: "h-control-sm px-inset-sm text-label-sm [&_svg]:size-icon-sm",
        md: "h-control-md px-inset-md text-label-md [&_svg]:size-icon-md",
        lg: "h-control-lg px-inset-lg text-label-lg [&_svg]:size-icon-lg",
      },
      iconOnly: { true: "aspect-square px-0", false: "" },
    },
    defaultVariants: { variant: "primary", size: "md", iconOnly: false },
  },
);

type Look = VariantProps<typeof buttonVariants>;

export type ButtonProps = Omit<ComponentProps<typeof BaseButton>, "className"> &
  Look & { loading?: boolean; className?: string };

export function Button({ variant, size, iconOnly, loading = false, disabled, className, children, ...props }: ButtonProps) {
  return (
    <BaseButton
      data-slot="button"
      aria-busy={loading || undefined}
      disabled={disabled || loading}
      // Someone who just pressed the button should not lose their place while it works.
      focusableWhenDisabled={loading}
      // It keeps focus while it works, so the ring may not fade.
      className={cn(buttonVariants({ variant, size, iconOnly }), loading && "cursor-progress data-disabled:opacity-100", className)}
      {...props}
    >
      {loading && (
        <span data-slot="button-spinner" className="absolute inset-0 grid place-items-center">
          <LoaderCircle aria-hidden className="animate-spin motion-reduce:animate-none" />
        </span>
      )}
      {/* Hidden from sight only, so the width and the name stay the same. */}
      <span data-slot="button-label" className={cn("inline-flex items-center gap-inline-sm", loading && "opacity-0")}>
        {children}
      </span>
    </BaseButton>
  );
}

export type ButtonLinkProps = Omit<useRender.ComponentProps<"a">, "className"> & Look & { className?: string };

/** A link that looks like a button. Pass a router's link with `render`. */
export function ButtonLink({ variant, size, iconOnly, className, render, ...props }: ButtonLinkProps) {
  return useRender({
    render,
    defaultTagName: "a",
    props: mergeProps<"a">({ className: cn(buttonVariants({ variant, size, iconOnly }), className) }, props),
    state: { slot: "button-link" },
  });
}
