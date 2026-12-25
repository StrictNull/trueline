"use client";

import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export function EmptyState({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="empty-state"
      className={cn("mx-auto flex max-w-form flex-col items-center gap-stack-sm p-inset-card text-center", className)}
      {...props}
    />
  );
}

/** One icon. It repeats what the title says, so screen readers skip it. */
export function EmptyStateIcon({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="empty-state-icon"
      aria-hidden
      className={cn(
        "mb-stack-sm grid size-control-lg place-items-center rounded-control bg-muted text-muted-foreground [&_svg]:size-icon-lg",
        className,
      )}
      {...props}
    />
  );
}

/** A heading. Pass another level with `render={<h2 />}`. */
export function EmptyStateTitle({ className, render, ...props }: useRender.ComponentProps<"h3">) {
  return useRender({
    render,
    defaultTagName: "h3",
    props: mergeProps<"h3">({ className: cn("text-balance text-heading-md text-foreground", className) }, props),
    state: { slot: "empty-state-title" },
  });
}

export function EmptyStateDescription({ className, ...props }: ComponentProps<"p">) {
  return (
    <p
      data-slot="empty-state-description"
      className={cn("text-pretty text-body-sm text-muted-foreground", className)}
      {...props}
    />
  );
}

export function EmptyStateAction({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="empty-state-action"
      className={cn("mt-stack-md flex flex-wrap justify-center gap-inline-md", className)}
      {...props}
    />
  );
}
