"use client";

import { Tabs as BaseTabs } from "@base-ui/react/tabs";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

type Styled<T> = Omit<T, "className"> & { className?: string };

export type TabsProps = Styled<ComponentProps<typeof BaseTabs.Root>>;

export function Tabs({ className, ...props }: TabsProps) {
  return (
    <BaseTabs.Root
      data-slot="tabs"
      className={cn("group/tabs flex gap-stack-md data-[orientation=horizontal]:flex-col", className)}
      {...props}
    />
  );
}

/** Give it an `aria-label` that says what the tabs are about. */
export function TabsList({ className, children, ...props }: Styled<ComponentProps<typeof BaseTabs.List>>) {
  return (
    // The line is outside the part that scrolls, so it stays put.
    <div
      className={cn(
        "relative shrink-0 before:absolute before:border-border",
        "group-data-[orientation=horizontal]/tabs:before:inset-x-0 group-data-[orientation=horizontal]/tabs:before:bottom-0 group-data-[orientation=horizontal]/tabs:before:border-b-thin",
        "group-data-[orientation=vertical]/tabs:before:inset-y-0 group-data-[orientation=vertical]/tabs:before:start-0 group-data-[orientation=vertical]/tabs:before:border-s-thin",
      )}
    >
      <BaseTabs.List
        data-slot="tabs-list"
        className={cn(
          "relative flex",
          "data-[orientation=horizontal]:gap-1 data-[orientation=horizontal]:overflow-x-auto data-[orientation=vertical]:flex-col data-[orientation=vertical]:gap-1",
          className,
        )}
        {...props}
      >
        {children}
        <BaseTabs.Indicator
          data-slot="tabs-indicator"
          className={cn(
            "absolute border-marker duration-normal ease-standard",
            // trueline-allow physical-direction: Base UI measures from the left in both directions
            "data-[orientation=horizontal]:bottom-0 data-[orientation=horizontal]:left-0 data-[orientation=horizontal]:border-b-thick data-[orientation=horizontal]:w-(--active-tab-width) data-[orientation=horizontal]:translate-x-(--active-tab-left) data-[orientation=horizontal]:transition-[translate,width]",
            "data-[orientation=vertical]:start-0 data-[orientation=vertical]:top-0 data-[orientation=vertical]:h-(--active-tab-height) data-[orientation=vertical]:border-s-thick data-[orientation=vertical]:translate-y-(--active-tab-top) data-[orientation=vertical]:transition-[translate,height]",
          )}
        />
      </BaseTabs.List>
    </div>
  );
}

export function TabsTab({ className, ...props }: Styled<ComponentProps<typeof BaseTabs.Tab>>) {
  return (
    <BaseTabs.Tab
      data-slot="tabs-tab"
      className={cn(
        "inline-flex h-control-md shrink-0 cursor-pointer select-none items-center gap-inline-sm whitespace-nowrap rounded-control px-inset-sm",
        "text-label-md text-muted-foreground transition-control hover:text-foreground data-active:text-foreground pointer-coarse:min-h-target-touch",
        // Inside the tab, because the list cuts off what sticks out when it scrolls. A ring of the app itself would stick out.
        "outline-none focus-visible:-outline-offset-2! focus-visible:outline-focus! focus-visible:outline-ring! focus-visible:outline-solid!",
        "focus-visible:[box-shadow:none]!",
        "data-disabled:cursor-not-allowed data-disabled:opacity-disabled data-disabled:hover:text-muted-foreground",
        "[&_svg]:size-icon-md [&_svg]:shrink-0",
        className,
      )}
      {...props}
    />
  );
}

export function TabsPanel({ className, ...props }: Styled<ComponentProps<typeof BaseTabs.Panel>>) {
  return (
    <BaseTabs.Panel
      data-slot="tabs-panel"
      className={cn(
        "min-w-0 flex-1 rounded-sm text-body-sm text-foreground",
        "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
        className,
      )}
      {...props}
    />
  );
}
