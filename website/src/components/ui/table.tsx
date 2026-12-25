"use client";

import { ScrollArea } from "@base-ui/react/scroll-area";
import { ArrowDown, ArrowUp, ChevronsUpDown } from "lucide-react";
import { type ComponentProps, type ReactNode, useId } from "react";
import { cn } from "@/lib/trueline";

export type TableProps = ComponentProps<"table"> & {
  /** Names the table: "Orders this week". */
  caption: ReactNode;
  /** Hides the caption from sight, for a table right below its own heading. */
  captionHidden?: boolean;
};

/** Scrolls sideways when it is too wide. Then it can be reached with Tab and scrolled with the arrow keys. */
export function Table({ caption, captionHidden = false, className, children, ...props }: TableProps) {
  const captionId = useId();
  return (
    <ScrollArea.Root data-slot="table-root" className="relative w-full data-has-overflow-x:pb-2.5">
      <ScrollArea.Viewport
        data-slot="table-viewport"
        role="region"
        aria-labelledby={captionId}
        className="relative overscroll-x-contain rounded-sm outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid"
      >
        <table
          data-slot="table"
          className={cn("w-full border-collapse text-start text-body-sm text-foreground", className)}
          {...props}
        >
          <caption id={captionId} data-slot="table-caption" className={cn("text-start", captionHidden ? "sr-only" : "px-inset-cell pb-stack-sm")}>
            <span className="sticky start-0 inline-block text-heading-sm">{caption}</span>
          </caption>
          {children}
        </table>
      </ScrollArea.Viewport>
      <ScrollArea.Scrollbar data-slot="table-scrollbar" orientation="horizontal" className="mx-inset-cell flex h-2.5 items-end">
        <ScrollArea.Thumb className="h-1 rounded-full bg-border-strong" />
      </ScrollArea.Scrollbar>
    </ScrollArea.Root>
  );
}

export function TableHeader({ className, ...props }: ComponentProps<"thead">) {
  return (
    <thead
      data-slot="table-header"
      className={cn("border-border border-b-thin text-muted-foreground [&>tr]:border-b-0 [&>tr]:hover:bg-ghost", className)}
      {...props}
    />
  );
}

export function TableBody({ className, ...props }: ComponentProps<"tbody">) {
  return <tbody data-slot="table-body" className={cn("[&>tr:last-child]:border-b-0", className)} {...props} />;
}

/** Totals. */
export function TableFooter({ className, ...props }: ComponentProps<"tfoot">) {
  return (
    <tfoot
      data-slot="table-footer"
      className={cn("border-border border-t-thin text-label-md [&>tr]:border-b-0 [&>tr]:hover:bg-ghost", className)}
      {...props}
    />
  );
}

export type TableRowProps = ComponentProps<"tr"> & {
  /** Marks the row with a tint and a line at the start. Also check its checkbox, or set `aria-current`, for screen readers. */
  selected?: boolean;
};

export function TableRow({ selected = false, className, ...props }: TableRowProps) {
  return (
    <tr
      data-slot="table-row"
      data-selected={selected || undefined}
      className={cn(
        "group/row border-border border-b-thin transition-control",
        // A chosen row keeps its colour under the pointer, also when that comes from a class such as `data-selected:bg-warning`.
        selected ? "data-selected:bg-selected data-selected:text-selected-foreground" : "hover:bg-muted",
        className,
      )}
      {...props}
    />
  );
}

type Sort = "ascending" | "descending" | "none";

export type TableHeadProps = ComponentProps<"th"> & {
  /** Aligns with the numbers below. */
  numeric?: boolean;
  /** How the table is sorted by this column. Leave it out when the column cannot be sorted. */
  sort?: Sort | undefined;
  /** Called when someone presses the column name. */
  onSort?: () => void;
};

const sortIcons = { ascending: ArrowUp, descending: ArrowDown, none: ChevronsUpDown };

/** The name of a column. */
export function TableHead({ numeric = false, sort, onSort, className, children, ...props }: TableHeadProps) {
  const Icon = sort && sortIcons[sort];
  return (
    <th
      data-slot="table-head"
      scope="col"
      aria-sort={sort === "none" ? undefined : sort}
      className={cn("h-control-md whitespace-nowrap px-inset-cell text-start align-middle text-label-sm font-medium", numeric && "text-end", className)}
      {...props}
    >
      {Icon ? (
        <button
          type="button"
          data-slot="table-sort"
          onClick={onSort}
          className={cn(
            "-mx-2 inline-flex min-h-control-sm cursor-pointer items-center gap-1 rounded-control px-2 transition-control hover:bg-accent hover:text-accent-foreground active:bg-accent-pressed active:text-accent-foreground pointer-coarse:min-h-target-touch",
            "outline-none focus-visible:-outline-offset-2 focus-visible:outline-focus focus-visible:outline-ring focus-visible:outline-solid",
            // The arrow goes first, so the name still ends where the numbers end.
            numeric && "flex-row-reverse",
            sort !== "none" && "text-foreground",
          )}
        >
          {children}
          <Icon aria-hidden data-slot="table-sort-icon" className="size-icon-sm shrink-0" />
        </button>
      ) : (
        children
      )}
    </th>
  );
}

export type TableCellProps = ComponentProps<"td"> & {
  /** Ends at the same edge, with figures of equal width, so amounts are easy to compare. */
  numeric?: boolean;
};

export function TableCell({ numeric = false, className, ...props }: TableCellProps) {
  return (
    <td
      data-slot="table-cell"
      className={cn(
        "p-inset-cell align-middle",
        numeric && "whitespace-nowrap text-end tabular-nums",
        "group-data-selected/row:first:relative group-data-selected/row:first:before:absolute group-data-selected/row:first:before:inset-y-0 group-data-selected/row:first:before:start-0 group-data-selected/row:first:before:border-marker group-data-selected/row:first:before:border-s-thick",
        className,
      )}
      {...props}
    />
  );
}
