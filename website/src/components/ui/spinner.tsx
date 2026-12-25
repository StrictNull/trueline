import { type VariantProps, cva } from "class-variance-authority";
import { LoaderCircle } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

const spinnerVariants = cva("inline-flex items-center gap-inline-sm text-muted-foreground", {
  variants: {
    size: {
      sm: "text-label-sm [&_svg]:size-icon-sm",
      md: "text-label-md [&_svg]:size-icon-md",
      lg: "text-label-lg [&_svg]:size-icon-lg",
    },
  },
  defaultVariants: { size: "md" },
});

export type SpinnerProps = ComponentProps<"span"> & VariantProps<typeof spinnerVariants> & { label?: string };

/** Text inside is shown next to the icon. Without it, `label` is there for screen readers only. */
export function Spinner({ size, label = "Loading", className, children, ...props }: SpinnerProps) {
  return (
    <span data-slot="spinner" role="status" className={cn(spinnerVariants({ size }), className)} {...props}>
      <LoaderCircle aria-hidden data-slot="spinner-icon" className="shrink-0 animate-spin motion-reduce:animate-none" />
      {children ? <span data-slot="spinner-label">{children}</span> : <span className="sr-only">{label}</span>}
    </span>
  );
}
