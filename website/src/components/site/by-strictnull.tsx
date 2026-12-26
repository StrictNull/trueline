import { cn } from "@/lib/trueline";

/** Says who makes this, above the headline of the front page. Portreeve and rivvet have the same line. */
export function ByStrictNull({ className, tabIndex }: { className?: string; tabIndex?: number }) {
  return (
    <a
      href="https://strictnull.dev"
      tabIndex={tabIndex}
      className={cn("group inline-flex min-h-target-min items-center gap-inline-sm rounded-sm text-label-lg outline-current outline-offset-4 focus-visible:outline-focus focus-visible:outline-solid pointer-coarse:min-h-target-touch", className)}
    >
      <span className="font-normal">by</span>
      {/* Nine bytes, and one of them is null. */}
      <svg viewBox="0 0 22 22" aria-hidden className="size-icon-md">
        <path fill="currentColor" d="M0 0h6v6H0zM8 0h6v6H8zM16 0h6v6h-6zM0 8h6v6H0zM8 8h6v6H8zM0 16h6v6H0zM8 16h6v6H8zM16 16h6v6h-6z" />
        <path fill="none" stroke="currentColor" d="M16.5 8.5h5v5h-5z" />
      </svg>
      <span className="font-bold underline-offset-4 group-hover:underline">StrictNull</span>
    </a>
  );
}
