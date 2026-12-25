import { type VariantProps, cva } from "class-variance-authority";
import { CircleCheck, CircleX, Info, TriangleAlert } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

const icons = { info: Info, success: CircleCheck, warning: TriangleAlert, danger: CircleX };
const names = { info: "Note", success: "Success", warning: "Warning", danger: "Error" };

const calloutVariants = cva("flex gap-inline-md rounded-card border border-thin p-inset-md text-body-sm", {
  variants: {
    status: {
      info: "border-info-border bg-info-subtle text-info-subtle-foreground",
      success: "border-success-border bg-success-subtle text-success-subtle-foreground",
      warning: "border-warning-border bg-warning-subtle text-warning-subtle-foreground",
      danger: "border-danger-border bg-danger-subtle text-danger-subtle-foreground",
    },
  },
  defaultVariants: { status: "info" },
});

export type CalloutProps = ComponentProps<"div"> & VariantProps<typeof calloutVariants> & { iconLabel?: string };

export function Callout({ status, iconLabel, className, children, ...props }: CalloutProps) {
  const Icon = icons[status ?? "info"];
  return (
    <div data-slot="callout" className={cn(calloutVariants({ status }), className)} {...props}>
      {/* As high as one line of text, so it stays level with the first one. */}
      <span data-slot="callout-icon" className="flex h-lh shrink-0 items-center">
        <Icon role="img" aria-label={iconLabel || names[status ?? "info"]} className="size-icon-md" />
      </span>
      <div className="flex min-w-0 flex-1 flex-col gap-1 wrap-break-word">{children}</div>
    </div>
  );
}

export function CalloutTitle({ className, ...props }: ComponentProps<"p">) {
  return <p data-slot="callout-title" className={cn("font-semibold", className)} {...props} />;
}

export function CalloutDescription({ className, ...props }: ComponentProps<"div">) {
  return <div data-slot="callout-description" className={cn("text-pretty", className)} {...props} />;
}

export function CalloutActions({ className, ...props }: ComponentProps<"div">) {
  return <div data-slot="callout-actions" className={cn("mt-2 flex flex-wrap gap-inline-md", className)} {...props} />;
}
