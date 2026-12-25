"use client";

import { Avatar as BaseAvatar } from "@base-ui/react/avatar";
import { type VariantProps, cva } from "class-variance-authority";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

export const avatarVariants = cva(
  "relative inline-flex shrink-0 select-none items-center justify-center overflow-hidden rounded-full bg-muted align-middle text-foreground",
  {
    variants: {
      size: {
        sm: "size-control-sm text-label-sm",
        md: "size-control-md text-label-md",
        lg: "size-control-lg text-label-lg",
      },
    },
    defaultVariants: { size: "md" },
  },
);

/** First letter of the first and the last word. */
function initials(name: string) {
  const words = name.trim().split(/\s+/);
  const picked = words.filter((_, index) => index === 0 || index === words.length - 1);
  return picked.map((word) => [...word][0] ?? "").join("").toLocaleUpperCase();
}

export type AvatarProps = Omit<ComponentProps<typeof BaseAvatar.Root>, "className" | "children"> &
  VariantProps<typeof avatarVariants> & {
    /** Who or what this is. Gives the initials too. */
    name: string;
    src?: string;
    className?: string;
  };

/** Shows initials until the image has loaded, and when it fails. Add `aria-hidden` when the name is written next to it. */
export function Avatar({ name, src, size, className, ...props }: AvatarProps) {
  return (
    <BaseAvatar.Root
      data-slot="avatar"
      role="img"
      aria-label={name}
      className={cn(avatarVariants({ size }), className)}
      {...props}
    >
      {src && (
        <BaseAvatar.Image
          data-slot="avatar-image"
          src={src}
          alt=""
          className="size-full object-cover transition-overlay data-starting-style:opacity-0"
        />
      )}
      <BaseAvatar.Fallback data-slot="avatar-initials">{initials(name)}</BaseAvatar.Fallback>
    </BaseAvatar.Root>
  );
}

/** Overlaps the avatars inside it. Give it an `aria-label`. */
export function AvatarGroup({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="avatar-group"
      role="group"
      className={cn(
        "isolate flex items-center -space-x-2 *:box-content *:border *:border-background *:border-thick",
        // The outer ring cannot be seen, so the group would look indented.
        "ms-[calc(var(--border-width-thick)*-1)]",
        className,
      )}
      {...props}
    />
  );
}

export type AvatarCountProps = Omit<ComponentProps<"span">, "children"> &
  VariantProps<typeof avatarVariants> & {
    count: number;
    /** What a screen reader says: "12 more guests". */
    label: string;
  };

/** How many are left out of a group. Goes last. */
export function AvatarCount({ count, label, size, className, ...props }: AvatarCountProps) {
  return (
    <span
      data-slot="avatar-count"
      role="img"
      aria-label={label}
      // Keeps the plus sign in front of the number in right-to-left text.
      dir="ltr"
      className={cn(avatarVariants({ size }), "text-muted-foreground tabular-nums", className)}
      {...props}
    >
      +{count}
    </span>
  );
}
