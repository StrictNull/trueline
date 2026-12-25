"use client";

import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { ChevronRight } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

/** The way back, from the top page to this one. Wraps on small screens. */
export function Breadcrumb({ "aria-label": label = "Breadcrumb", className, children, ...props }: ComponentProps<"nav">) {
  return (
    <nav data-slot="breadcrumb" aria-label={label} className={className} {...props}>
      <ol
        data-slot="breadcrumb-list"
        className="flex flex-wrap items-center gap-x-inline-sm text-body-sm text-muted-foreground"
      >
        {children}
      </ol>
    </nav>
  );
}

/** Draws the arrow in front of itself, except in the first item. */
export function BreadcrumbItem({ className, children, ...props }: ComponentProps<"li">) {
  return (
    <li
      data-slot="breadcrumb-item"
      className={cn("group/item inline-flex min-w-0 items-center gap-inline-sm", className)}
      {...props}
    >
      <ChevronRight
        aria-hidden
        data-slot="breadcrumb-separator"
        className="size-icon-sm shrink-0 text-muted-foreground group-first/item:hidden rtl:-scale-x-100"
      />
      {children}
    </li>
  );
}

/** Pass a router's link with `render`. */
export function BreadcrumbLink({ className, render, ...props }: useRender.ComponentProps<"a">) {
  return useRender({
    render,
    defaultTagName: "a",
    props: mergeProps<"a">(
      {
        className: cn(
          "inline-flex min-h-target-min min-w-0 items-center gap-inline-sm rounded-sm transition-control hover:text-foreground hover:underline hover:underline-offset-4 pointer-coarse:min-h-target-touch [&_svg]:size-icon-md [&_svg]:shrink-0",
          "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
          className,
        ),
      },
      props,
    ),
    state: { slot: "breadcrumb-link" },
  });
}

/** This page. It is the last item, and not a link, because you are already here. */
export function BreadcrumbPage({ className, ...props }: ComponentProps<"span">) {
  return (
    <span
      data-slot="breadcrumb-page"
      aria-current="page"
      className={cn("min-w-0 truncate font-medium text-foreground", className)}
      {...props}
    />
  );
}
