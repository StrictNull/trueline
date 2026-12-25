import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export function Bob({ className, ...props }: ComponentProps<"button">) {
  return (
    <button
      type="button"
      role="slider"
      aria-label="The line. Everything left of it follows the design system"
      aria-valuemin={4}
      aria-valuemax={98}
      className={cn(
        "hero-bob group absolute bottom-0 h-28 w-14 cursor-ew-resize touch-none rounded-lg outline-none",
        "focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-foreground focus-visible:outline-solid",
        className,
      )}
      {...props}
    >
      <svg viewBox="0 0 56 112" aria-hidden className="size-full fill-foreground stroke-background" strokeWidth="2">
        <path d="M22 2h12v9h3a3 3 0 0 1 3 3v8h6a7 7 0 0 1 7 7v14c0 3-.7 5-2 7.5L31 108a3.5 3.5 0 0 1-6 0L5 50.5C3.7 48 3 46 3 43V29a7 7 0 0 1 7-7h6v-8a3 3 0 0 1 3-3h3z" />
        <path d="M19 35l-6 6 6 6M37 35l6 6-6 6" className="fill-none" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    </button>
  );
}
