"use client";

import { Popover as BasePopover } from "@base-ui/react/popover";
import type { ComponentProps, ElementType } from "react";
import { cn, popupHome } from "@/lib/trueline";

type Styled<T extends ElementType> = Omit<ComponentProps<T>, "className"> & { className?: string };

const sides = { top: "top", bottom: "bottom", start: "inline-start", end: "inline-end" } as const;

export function Popover<TPayload>(props: BasePopover.Root.Props<TPayload>) {
  return <BasePopover.Root {...props} />;
}

export function PopoverTrigger(props: ComponentProps<typeof BasePopover.Trigger>) {
  return <BasePopover.Trigger data-slot="popover-trigger" {...props} />;
}

export function PopoverClose(props: ComponentProps<typeof BasePopover.Close>) {
  return <BasePopover.Close data-slot="popover-close" {...props} />;
}

export type PopoverContentProps = Styled<typeof BasePopover.Popup> & {
  side?: keyof typeof sides;
  align?: "start" | "center" | "end";
};

/** Flips to the other side when there is no room. */
export function PopoverContent({ side = "bottom", align = "start", className, ...props }: PopoverContentProps) {
  return (
    <BasePopover.Portal container={popupHome}>
      <BasePopover.Positioner className="z-dropdown" side={sides[side]} align={align} sideOffset={8} collisionPadding={8}>
        <BasePopover.Popup
          data-slot="popover"
          className={cn(
            "flex max-h-(--available-height) w-80 max-w-(--available-width) flex-col gap-stack-md overflow-y-auto overscroll-contain p-inset-lg",
            "rounded-overlay border border-thin border-border bg-popover text-popover-foreground shadow-overlay",
            "origin-(--transform-origin) transition-overlay data-starting-style:scale-95 data-starting-style:opacity-0",
            "data-ending-style:scale-95 data-ending-style:opacity-0 data-ending-style:duration-fast",
            "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
            className,
          )}
          {...props}
        />
      </BasePopover.Positioner>
    </BasePopover.Portal>
  );
}

export function PopoverHeader({ className, ...props }: ComponentProps<"div">) {
  return <div data-slot="popover-header" className={cn("flex flex-col gap-1", className)} {...props} />;
}

export function PopoverTitle({ className, ...props }: Styled<typeof BasePopover.Title>) {
  return <BasePopover.Title data-slot="popover-title" className={cn("text-heading-sm wrap-break-word", className)} {...props} />;
}

export function PopoverDescription({ className, ...props }: Styled<typeof BasePopover.Description>) {
  return (
    <BasePopover.Description
      data-slot="popover-description"
      className={cn("text-body-sm text-pretty text-muted-foreground", className)}
      {...props}
    />
  );
}
