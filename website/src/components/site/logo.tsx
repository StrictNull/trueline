import { cn } from "@/lib/trueline";

/** A plumb bob: the weight on a string that shows what vertical is. */
export function Mark({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden className={cn("size-icon-lg", className)}>
      <path d="M11.1 0h1.8v5h1.6a.9.9 0 0 1 .9.9v1.6h2.2a1.6 1.6 0 0 1 1.6 1.6v2.6c0 .7-.2 1.3-.5 1.9l-5.6 9.7a1.3 1.3 0 0 1-2.2 0l-5.6-9.7c-.3-.6-.5-1.2-.5-1.9V9.1a1.6 1.6 0 0 1 1.6-1.6h2.2V5.9a.9.9 0 0 1 .9-.9h1.6z" />
    </svg>
  );
}

export function Logo() {
  return (
    <span className="inline-flex items-center gap-inline-sm font-heading text-heading-md leading-none">
      <Mark className="text-link" />
      Trueline
    </span>
  );
}
