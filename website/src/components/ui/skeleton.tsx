import { type VariantProps, cva } from "class-variance-authority";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

const skeletonVariants = cva("block animate-pulse bg-muted motion-reduce:animate-none", {
  variants: {
    shape: {
      // One line of text high, so nothing moves when the real text arrives.
      text: "h-lh rounded-control bg-clip-content py-[calc((1lh-1cap)/2)]",
      block: "rounded-control",
      circle: "aspect-square rounded-full",
    },
  },
  defaultVariants: { shape: "block" },
});

export type SkeletonProps = ComponentProps<"span"> & VariantProps<typeof skeletonVariants>;

export function Skeleton({ shape, className, ...props }: SkeletonProps) {
  return <span data-slot="skeleton" aria-hidden className={cn(skeletonVariants({ shape }), className)} {...props} />;
}
