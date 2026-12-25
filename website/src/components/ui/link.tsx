"use client";

import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { type VariantProps, cva } from "class-variance-authority";
import { ArrowUpRight } from "lucide-react";
import { cn } from "@/lib/trueline";

export const linkVariants = cva(
  [
    "cursor-pointer rounded-sm text-link decoration-1 underline-offset-4 hover:decoration-2",
    "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
    "[&_svg]:size-icon-sm [&_svg]:shrink-0",
  ],
  {
    variants: {
      variant: {
        inline: "underline [&_svg]:ms-0.5",
        standalone: "inline-flex min-h-target-min items-center gap-inline-sm text-label-md hover:underline pointer-coarse:min-h-target-touch",
      },
    },
    defaultVariants: { variant: "inline" },
  },
);

export type LinkProps = Omit<useRender.ComponentProps<"a">, "className"> &
  VariantProps<typeof linkVariants> & {
    className?: string;
    /** Opens in a new tab, and says so. */
    external?: boolean;
    /** Read after the link text when `external` is on. */
    externalLabel?: string;
  };

/** Pass a router's link with `render`. */
export function Link({
  variant,
  external = false,
  externalLabel = "opens in a new tab",
  className,
  render,
  children,
  ...props
}: LinkProps) {
  return useRender({
    render,
    defaultTagName: "a",
    props: mergeProps<"a">(
      {
        className: cn(linkVariants({ variant }), className),
        ...(external && { target: "_blank", rel: "noreferrer" }),
        children: external ? (
          <>
            {children}
            {/* The word joiner keeps the arrow on the same line as the last word. */}
            <span data-slot="link-icon" className="whitespace-nowrap">
              {"\u2060"}
              <ArrowUpRight aria-hidden className="inline align-middle rtl:-scale-x-100" />
              <span className="sr-only"> ({externalLabel})</span>
            </span>
          </>
        ) : (
          children
        ),
      },
      props,
    ),
    state: { slot: "link" },
  });
}
