"use client";

import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { PanelLeft } from "lucide-react";
import { type ComponentProps, createContext, type ReactElement, type ReactNode, useContext, useEffect, useId, useState } from "react";
import { cn } from "@/lib/trueline";
import { Button, type ButtonProps } from "@/components/ui/button";
import { Sheet, SheetContent, SheetTitle } from "@/components/ui/sheet";
import { Tooltip } from "@/components/ui/tooltip";

type State = {
  id: string;
  collapsed: boolean;
  setCollapsed: (collapsed: boolean) => void;
  sheetOpen: boolean;
  setSheetOpen: (open: boolean) => void;
};

const SidebarContext = createContext<State | null>(null);

function useSidebar() {
  const state = useContext(SidebarContext);
  if (!state) throw new Error("Put the sidebar and its trigger inside a SidebarProvider.");
  return state;
}

export type SidebarProviderProps = ComponentProps<"div"> & {
  /** Only icons. Leave it out to let the sidebar remember this by itself. */
  collapsed?: boolean;
  defaultCollapsed?: boolean;
  /** A good place to save the choice. */
  onCollapsedChange?: (collapsed: boolean) => void;
};

/** Goes around the sidebar and the page next to it. */
export function SidebarProvider({
  collapsed: controlled,
  defaultCollapsed = false,
  onCollapsedChange,
  className,
  ...props
}: SidebarProviderProps) {
  const id = useId();
  const [own, setOwn] = useState(defaultCollapsed);
  const [sheetOpen, setSheetOpen] = useState(false);
  const setCollapsed = (next: boolean) => {
    setOwn(next);
    onCollapsedChange?.(next);
  };

  // The sheet is only for small screens, so it closes when the screen becomes large enough for the sidebar.
  useEffect(() => {
    if (!sheetOpen) return;
    const breakpoint = getComputedStyle(document.documentElement).getPropertyValue("--breakpoint-md");
    const large = window.matchMedia(`(min-width: ${breakpoint})`);
    const close = () => setSheetOpen(false);
    large.addEventListener("change", close);
    return () => large.removeEventListener("change", close);
  }, [sheetOpen]);

  return (
    <SidebarContext.Provider value={{ id, collapsed: controlled ?? own, setCollapsed, sheetOpen, setSheetOpen }}>
      <div data-slot="sidebar-provider" className={cn("flex min-h-svh w-full", className)} {...props} />
    </SidebarContext.Provider>
  );
}

export type SidebarProps = ComponentProps<"nav"> & {
  /** What a screen reader calls it. */
  label?: string;
  closeLabel?: string;
};

/** Next to the page on large screens, and in a sheet on small ones. */
export function Sidebar({ label = "Main menu", closeLabel = "Close", className, children, ...props }: SidebarProps) {
  const state = useSidebar();
  return (
    <>
      <nav
        id={state.id}
        data-slot="sidebar"
        aria-label={label}
        data-collapsed={state.collapsed || undefined}
        className={cn(
          "group/sidebar sticky top-0 hidden h-svh w-64 shrink-0 flex-col overflow-hidden md:flex",
          "border-sidebar-border border-e-thin bg-sidebar text-sidebar-foreground transition-[width] duration-normal ease-standard",
          // One square link, and the space on both sides of it.
          "data-collapsed:w-[calc(var(--spacing-control-md)+var(--spacing)*4+var(--border-width-thin))]",
          className,
        )}
        {...props}
      >
        {children}
      </nav>
      <Sheet open={state.sheetOpen} onOpenChange={state.setSheetOpen}>
        <SheetContent side="start" closeLabel={closeLabel} className="max-w-72 gap-0 bg-sidebar py-0 text-sidebar-foreground md:hidden">
          <SheetTitle className="sr-only">{label}</SheetTitle>
          <SidebarContext.Provider value={{ ...state, collapsed: false }}>
            <nav data-slot="sidebar" aria-label={label} className="group/sidebar flex min-h-0 flex-1 flex-col">
              {children}
            </nav>
          </SidebarContext.Provider>
        </SheetContent>
      </Sheet>
    </>
  );
}

export type SidebarTriggerProps = Omit<ButtonProps, "children" | "iconOnly"> & { label?: string };

/** Goes in the header of the page. Folds the sidebar, or opens the sheet on small screens. */
export function SidebarTrigger({ label = "Main menu", className, ...props }: SidebarTriggerProps) {
  const { id, collapsed, setCollapsed, sheetOpen, setSheetOpen } = useSidebar();
  const shared = { "data-slot": "sidebar-trigger", variant: "ghost", iconOnly: true, "aria-label": label, ...props } as const;
  const icon = <PanelLeft aria-hidden className="rtl:-scale-x-100" />;
  return (
    <>
      <Button
        {...shared}
        aria-expanded={!collapsed}
        aria-controls={id}
        onClick={() => setCollapsed(!collapsed)}
        className={cn("max-md:hidden", className)}
      >
        {icon}
      </Button>
      <Button
        {...shared}
        aria-expanded={sheetOpen}
        aria-haspopup="dialog"
        onClick={() => setSheetOpen(true)}
        className={cn("md:hidden", className)}
      >
        {icon}
      </Button>
    </>
  );
}

export function SidebarHeader({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="sidebar-header"
      className={cn("flex shrink-0 items-center gap-inline-md overflow-hidden p-2 text-label-md", className)}
      {...props}
    />
  );
}

/** Scrolls when there are more links than fit. */
export function SidebarContent({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="sidebar-content"
      className={cn("flex min-h-0 flex-1 flex-col gap-stack-md overflow-y-auto overflow-x-hidden px-2 py-1", className)}
      {...props}
    />
  );
}

/** Stays at the bottom. */
export function SidebarFooter({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="sidebar-footer"
      className={cn(
        "flex shrink-0 items-center gap-inline-md overflow-hidden border-sidebar-border border-t-thin p-2 text-label-md",
        className,
      )}
      {...props}
    />
  );
}

/** Text in the header or footer. Out of sight when the sidebar is folded, but still read by screen readers. */
export function SidebarText({ className, ...props }: ComponentProps<"span">) {
  return (
    <span
      data-slot="sidebar-text"
      className={cn("min-w-0 flex-1 truncate group-data-collapsed/sidebar:sr-only", className)}
      {...props}
    />
  );
}

export type SidebarGroupProps = ComponentProps<"div"> & { label?: string };

/** A list of links. With a label when there is more than one group. */
export function SidebarGroup({ label, className, children, ...props }: SidebarGroupProps) {
  const id = useId();
  return (
    <div data-slot="sidebar-group" className={cn("group/list flex flex-col", className)} {...props}>
      {label && (
        <div
          id={id}
          data-slot="sidebar-group-label"
          className="px-[calc((var(--spacing-control-md)-var(--spacing-icon-md))/2)] pb-stack-sm text-caption-md text-sidebar-foreground group-data-collapsed/sidebar:sr-only"
        >
          {label}
        </div>
      )}
      <ul
        aria-labelledby={label ? id : undefined}
        className="flex flex-col gap-0.5 border-sidebar-border group-not-first/list:group-data-collapsed/sidebar:border-t-thin group-not-first/list:group-data-collapsed/sidebar:pt-stack-md"
      >
        {children}
      </ul>
    </div>
  );
}

export type SidebarLinkProps = Omit<useRender.ComponentProps<"a">, "children" | "className"> & {
  label: string;
  icon: ReactNode;
  /** The page you are on. */
  current?: boolean;
  /** A short number or word at the end. Becomes a dot when the sidebar is folded. */
  badge?: ReactNode;
  className?: string;
};

/** Pass a router's link with `render`. */
export function SidebarLink({ label, icon, current = false, badge, className, render, ...props }: SidebarLinkProps) {
  const { collapsed, setSheetOpen } = useSidebar();
  const link = useRender({
    render,
    defaultTagName: "a",
    props: mergeProps<"a">(
      {
        "aria-label": label,
        "aria-current": current ? "page" : undefined,
        onClick: () => setSheetOpen(false),
        className: cn(
          "relative flex h-control-md w-full items-center gap-inline-md rounded-control px-[calc((var(--spacing-control-md)-var(--spacing-icon-md))/2)]",
          "text-label-md text-sidebar-foreground transition-control hover:bg-sidebar-accent hover:text-sidebar-accent-foreground pointer-coarse:min-h-target-touch",
          "aria-[current=page]:bg-sidebar-accent aria-[current=page]:text-sidebar-accent-foreground",
          // A line at the start, because the tint alone is hard to see.
          "aria-[current=page]:before:absolute aria-[current=page]:before:inset-y-2 aria-[current=page]:before:start-0 aria-[current=page]:before:border-marker aria-[current=page]:before:border-s-thick",
          "outline-none focus-visible:z-1 focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-sidebar-ring focus-visible:outline-solid",
          "[&_svg]:size-icon-md [&_svg]:shrink-0",
          className,
        ),
        children: (
          <>
            {icon}
            <span className={cn("truncate group-data-collapsed/sidebar:hidden", badge != null && "pe-8")}>{label}</span>
          </>
        ),
      },
      props,
    ),
    state: { slot: "sidebar-link" },
  }) as ReactElement<{ "aria-label"?: string }>;
  return (
    <li data-slot="sidebar-item" className="group/item relative">
      <Tooltip content={label} side="end" disabled={!collapsed}>
        {link}
      </Tooltip>
      {badge != null && (
        <span
          data-slot="sidebar-badge"
          className={cn(
            "pointer-events-none absolute end-inset-sm z-1 top-0 flex h-full items-center text-caption-md text-sidebar-foreground tabular-nums",
            "group-hover/item:text-sidebar-accent-foreground group-has-[[aria-current=page]]/item:text-sidebar-accent-foreground",
            "group-data-collapsed/sidebar:end-1.5 group-data-collapsed/sidebar:top-1.5 group-data-collapsed/sidebar:size-2 group-data-collapsed/sidebar:overflow-hidden group-data-collapsed/sidebar:rounded-full group-data-collapsed/sidebar:bg-marker group-data-collapsed/sidebar:indent-4",
          )}
        >
          {badge}
        </span>
      )}
    </li>
  );
}
