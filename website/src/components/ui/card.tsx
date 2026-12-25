"use client";

import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { cva, type VariantProps } from "class-variance-authority";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export const cardVariants = cva(
  [
    "relative flex flex-col gap-stack-md rounded-card border border-thin border-border py-inset-card text-card-foreground transition-control",
    // Only a card with a card link reacts, because only then does the whole card do something.
    "has-data-[slot=card-link]:hover:border-border-strong has-data-[slot=card-link]:active:bg-muted",
  ],
  {
    variants: {
      variant: {
        raised: "bg-card shadow-raised",
        sunken: "bg-muted",
      },
    },
    defaultVariants: { variant: "raised" },
  },
);

export type CardProps = ComponentProps<"div"> & VariantProps<typeof cardVariants>;

export function Card({ variant, className, ...props }: CardProps) {
  return <div data-slot="card" className={cn(cardVariants({ variant }), className)} {...props} />;
}

/** A picture or a map that reaches the edges of the card. Goes first. */
export function CardMedia({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="card-media"
      className={cn(
        // The border takes up space, so the inner corner is a little tighter than the outer one.
        "-mt-inset-card mb-1 overflow-hidden rounded-t-[calc(var(--radius-card)-var(--border-width-thin))] [&>img]:w-full",
        className,
      )}
      {...props}
    />
  );
}

/** Holds the title, a description and an action. They find their own place, whatever the order. */
export function CardHeader({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="card-header"
      className={cn("flex flex-wrap items-start gap-x-inline-md gap-y-stack-sm px-inset-card", className)}
      {...props}
    />
  );
}

/** A heading. Pass another level with `render={<h2 />}`. */
export function CardTitle({ className, render, ...props }: useRender.ComponentProps<"h3">) {
  return useRender({
    render,
    defaultTagName: "h3",
    props: mergeProps<"h3">({ className: cn("min-w-0 flex-1 text-heading-md", className) }, props),
    state: { slot: "card-title" },
  });
}

export function CardDescription({ className, ...props }: ComponentProps<"p">) {
  return (
    <p
      data-slot="card-description"
      className={cn("order-last w-full text-body-sm text-muted-foreground", className)}
      {...props}
    />
  );
}

/** As tall as one line of the title, so a button or a badge lines up with the first line. */
export function CardAction({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="card-action"
      className={cn("relative z-1 flex h-lh shrink-0 items-center gap-inline-sm text-heading-md", className)}
      {...props}
    />
  );
}

export function CardContent({ className, ...props }: ComponentProps<"div">) {
  return <div data-slot="card-content" className={cn("px-inset-card text-body-sm", className)} {...props} />;
}

/** Buttons and links here stay separate from the card link. */
export function CardFooter({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="card-footer"
      className={cn(
        "flex flex-wrap items-center gap-inline-md px-inset-card pt-stack-sm text-body-sm text-muted-foreground",
        "[&_a]:relative [&_a]:z-1 [&_button]:relative [&_button]:z-1",
        className,
      )}
      {...props}
    />
  );
}

/**
 * Makes the whole card a link. Goes inside the title, so screen readers read a short name and not the whole card.
 * Pass a router's link with `render`.
 */
export function CardLink({ className, render, ...props }: useRender.ComponentProps<"a">) {
  return useRender({
    render,
    defaultTagName: "a",
    props: mergeProps<"a">(
      {
        className: cn(
          // The whole card shows the focus, also in an app that gives every link a ring of its own.
          "outline-none! after:absolute after:inset-0 after:rounded-card focus-visible:[box-shadow:none]!",
          "focus-visible:after:outline-focus focus-visible:after:outline-offset-2 focus-visible:after:outline-ring focus-visible:after:outline-solid",
          className,
        ),
      },
      props,
    ),
    state: { slot: "card-link" },
  });
}
