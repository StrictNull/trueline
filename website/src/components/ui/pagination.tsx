"use client";

import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { ChevronLeft, ChevronRight, Ellipsis } from "lucide-react";
import type { ComponentProps, ReactElement } from "react";
import { cn } from "@/lib/trueline";

/** The first, the last and the pages around this one. Always as many places, so nothing moves while you press. */
function places(page: number, count: number): (number | "gap")[] {
  const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => from + i);
  if (count <= 7) return range(1, count);
  if (page <= 4) return [...range(1, 5), "gap", count];
  if (page >= count - 3) return [1, "gap", ...range(count - 4, count)];
  return [1, "gap", ...range(page - 1, page + 1), "gap", count];
}

export type PaginationProps = Omit<ComponentProps<"nav">, "children"> & {
  page: number;
  pageCount: number;
  /** Gives the link to a page: `(page) => <a href={`?page=${page}`} />`, or a router's link. */
  link: (page: number) => ReactElement;
  previousLabel?: string;
  nextLabel?: string;
  pageLabel?: (page: number) => string;
};

export function Pagination({
  page,
  pageCount,
  link,
  "aria-label": label = "Pages",
  previousLabel = "Previous page",
  nextLabel = "Next page",
  pageLabel = (page) => `Page ${page}`,
  className,
  ...props
}: PaginationProps) {
  return (
    <nav data-slot="pagination" aria-label={label} className={cn("@container w-full", className)} {...props}>
      <ul className="flex items-center justify-center gap-1">
        <li>
          <PaginationLink aria-label={previousLabel} render={page > 1 ? link(page - 1) : undefined}>
            <ChevronLeft aria-hidden className="rtl:-scale-x-100" />
          </PaginationLink>
        </li>
        {places(page, pageCount).map((place, index) => (
          // Hidden where there is no room for all of them.
          <li key={place === "gap" ? `gap-${index}` : place} className="hidden @md:block">
            {place === "gap" ? (
              <span data-slot="pagination-gap" className="grid size-control-md place-items-center text-muted-foreground">
                <Ellipsis aria-hidden className="size-icon-md" />
              </span>
            ) : (
              <PaginationLink aria-label={pageLabel(place)} aria-current={place === page ? "page" : undefined} render={link(place)}>
                {place}
              </PaginationLink>
            )}
          </li>
        ))}
        <li data-slot="pagination-status" className="px-inset-sm text-label-md text-foreground tabular-nums @md:hidden">
          {page} / {pageCount}
        </li>
        <li>
          <PaginationLink aria-label={nextLabel} render={page < pageCount ? link(page + 1) : undefined}>
            <ChevronRight aria-hidden className="rtl:-scale-x-100" />
          </PaginationLink>
        </li>
      </ul>
    </nav>
  );
}

/** Without `render` there is nowhere to go, so it stays in place but is off. */
function PaginationLink({ render, ...props }: useRender.ComponentProps<"a">) {
  return useRender({
    render,
    defaultTagName: "a",
    props: mergeProps<"a">(
      {
        ...(!render && { role: "link", "aria-disabled": true }),
        className: cn(
          "inline-flex h-control-md min-w-control-md cursor-pointer select-none items-center justify-center rounded-control border border-thin px-1 text-label-md tabular-nums transition-control",
          "border-ghost-border bg-ghost text-ghost-foreground hover:bg-accent hover:text-accent-foreground active:bg-accent-pressed active:text-accent-foreground",
          "pointer-coarse:min-h-target-touch pointer-coarse:min-w-target-touch",
          "aria-[current=page]:border-marker aria-[current=page]:bg-selected aria-[current=page]:text-selected-foreground forced-colors:aria-[current=page]:border-thick",
          "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
          "aria-disabled:pointer-events-none aria-disabled:opacity-disabled [&_svg]:size-icon-md [&_svg]:shrink-0",
        ),
      },
      props,
    ),
    state: { slot: "pagination-link" },
  });
}
