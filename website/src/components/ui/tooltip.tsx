"use client";

import { Tooltip as BaseTooltip } from "@base-ui/react/tooltip";
import { type ComponentProps, type ReactElement, useId } from "react";
import { cn } from "@/lib/trueline";

const sides = { top: "top", bottom: "bottom", start: "inline-start", end: "inline-end" } as const;

/** Around the app or a toolbar: after the first tooltip, the next ones open at once. */
export function TooltipProvider(props: ComponentProps<typeof BaseTooltip.Provider>) {
  return <BaseTooltip.Provider {...props} />;
}

export type TooltipProps = Omit<BaseTooltip.Root.Props, "children"> & {
  content: string;
  side?: keyof typeof sides;
  className?: string;
  /** One control that can have focus, such as a button. */
  children: ReactElement<{ "aria-label"?: string }>;
};

export function Tooltip({ content, side = "top", className, children, ...props }: TooltipProps) {
  const id = useId();
  // A screen reader would say the same words twice.
  const repeatsName = children.props["aria-label"] === content;
  return (
    <BaseTooltip.Root {...props}>
      <BaseTooltip.Trigger aria-describedby={repeatsName ? undefined : id} render={children} />
      <BaseTooltip.Portal>
        <BaseTooltip.Positioner className="z-tooltip" side={sides[side]} sideOffset={8} collisionPadding={8}>
          <BaseTooltip.Popup
            id={id}
            role="tooltip"
            data-slot="tooltip"
            className={cn(
              "w-max max-w-[min(var(--available-width),calc(var(--spacing)*64))] rounded-control bg-inverse px-inset-sm py-1.5",
              "text-body-sm text-pretty wrap-break-word text-inverse-foreground shadow-overlay",
              // Windows high contrast mode removes the background, and this becomes the edge.
              "outline-1 outline-transparent",
              "origin-(--transform-origin) transition-overlay data-starting-style:scale-95 data-starting-style:opacity-0",
              "data-ending-style:scale-95 data-ending-style:opacity-0 data-ending-style:duration-fast data-instant:transition-none",
              className,
            )}
          >
            {content}
          </BaseTooltip.Popup>
        </BaseTooltip.Positioner>
      </BaseTooltip.Portal>
    </BaseTooltip.Root>
  );
}
