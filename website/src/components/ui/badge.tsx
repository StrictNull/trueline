import { type VariantProps, cva } from "class-variance-authority";
import { CircleCheck, Info, OctagonAlert, TriangleAlert } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export const badgeVariants = cva(
  [
    "inline-flex min-h-target-min w-fit shrink-0 items-center gap-1 whitespace-nowrap rounded-full border border-thin px-2",
    "text-caption-md font-medium leading-none tabular-nums [&_svg]:size-icon-sm [&_svg]:shrink-0",
  ],
  {
    variants: {
      status: {
        neutral: "border-border bg-muted text-muted-foreground",
        success: "border-success-border bg-success-subtle text-success-subtle-foreground",
        warning: "border-warning-border bg-warning-subtle text-warning-subtle-foreground",
        danger: "border-danger-border bg-danger-subtle text-danger-subtle-foreground",
        info: "border-info-border bg-info-subtle text-info-subtle-foreground",
      },
    },
    defaultVariants: { status: "neutral" },
  },
);

/** A different shape for each status, so it does not depend on colour. */
const icons = { neutral: null, success: CircleCheck, warning: TriangleAlert, danger: OctagonAlert, info: Info };

export type BadgeProps = ComponentProps<"span"> &
  VariantProps<typeof badgeVariants> & {
    /** Shows the shape that belongs to the status. Turn it off when you add your own icon. */
    icon?: boolean;
  };

export function Badge({ status, icon = true, className, children, ...props }: BadgeProps) {
  const Icon = icons[status ?? "neutral"];
  return (
    <span data-slot="badge" className={cn(badgeVariants({ status }), className)} {...props}>
      {icon && Icon && <Icon data-slot="badge-icon" aria-hidden className="-ms-0.5" />}
      {children}
    </span>
  );
}
