import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export type KbdProps = ComponentProps<"kbd"> & {
  /** What a symbol is called: "Command" for ⌘. Screen readers read this instead. */
  label?: string;
};

/** One key. Put several next to each other for a combination. */
export function Kbd({ label, className, children, ...props }: KbdProps) {
  return (
    <kbd
      data-slot="kbd"
      className={cn(
        "inline-flex h-5 min-w-5 shrink-0 items-center justify-center rounded-sm border border-thin border-border bg-muted px-1",
        "font-sans text-caption-md leading-none text-muted-foreground tabular-nums",
        className,
      )}
      {...props}
    >
      {label ? (
        <>
          <span aria-hidden>{children}</span>
          <span className="sr-only">{label}</span>
        </>
      ) : (
        children
      )}
    </kbd>
  );
}
