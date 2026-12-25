"use client";

import { Menu as BaseMenu } from "@base-ui/react/menu";
import { Check, ChevronRight } from "lucide-react";
import type { ComponentProps, ElementType } from "react";
import { cn, popupHome } from "@/lib/trueline";

type Styled<T extends ElementType> = Omit<ComponentProps<T>, "className"> & { className?: string };

const popup = [
  "max-h-(--available-height) min-w-48 max-w-(--available-width) overflow-y-auto overscroll-contain p-1",
  "rounded-overlay border border-thin border-border bg-popover text-popover-foreground shadow-overlay",
  "origin-(--transform-origin) transition-overlay data-starting-style:scale-95 data-starting-style:opacity-0",
  "data-ending-style:scale-95 data-ending-style:opacity-0 data-ending-style:duration-fast data-instant:transition-none",
  "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
];

const row = [
  "flex min-h-control-sm cursor-default select-none items-center gap-inline-sm px-inset-sm py-1 text-body-sm pointer-coarse:min-h-target-touch",
  // Follows the corners of the menu.
  "rounded-[calc(var(--radius-overlay)-var(--border-width-thin)-var(--spacing))]",
  "outline-none focus-visible:-outline-offset-2 focus-visible:outline-focus focus-visible:outline-ring focus-visible:outline-solid",
  "data-disabled:cursor-not-allowed data-disabled:opacity-disabled [&_svg]:size-icon-md [&_svg]:shrink-0",
];

const item = [
  ...row,
  "data-highlighted:bg-accent data-highlighted:text-accent-foreground data-popup-open:bg-accent data-popup-open:text-accent-foreground",
  "active:bg-accent-pressed active:text-accent-foreground [&_svg]:text-muted-foreground data-highlighted:[&_svg]:text-inherit data-popup-open:[&_svg]:text-inherit",
];

export function Menu<TPayload>(props: BaseMenu.Root.Props<TPayload>) {
  return <BaseMenu.Root {...props} />;
}

export function MenuTrigger(props: ComponentProps<typeof BaseMenu.Trigger>) {
  return <BaseMenu.Trigger data-slot="menu-trigger" {...props} />;
}

export type MenuContentProps = Styled<typeof BaseMenu.Popup> & { align?: "start" | "center" | "end" };

export function MenuContent({ align = "start", className, ...props }: MenuContentProps) {
  return (
    <BaseMenu.Portal container={popupHome}>
      <BaseMenu.Positioner className="z-dropdown" align={align} sideOffset={4} collisionPadding={8}>
        <BaseMenu.Popup data-slot="menu" className={cn(popup, className)} {...props} />
      </BaseMenu.Positioner>
    </BaseMenu.Portal>
  );
}

export function MenuItem({ className, ...props }: Styled<typeof BaseMenu.Item>) {
  return <BaseMenu.Item data-slot="menu-item" className={cn(item, className)} {...props} />;
}

/** Goes to another page. Pass a router's link with `render`. */
export function MenuLinkItem({ className, ...props }: Styled<typeof BaseMenu.LinkItem>) {
  return <BaseMenu.LinkItem data-slot="menu-item" closeOnClick className={cn(item, className)} {...props} />;
}

/** Deletes or cannot be undone. Goes last, after a separator. */
export function MenuDangerItem({ className, ...props }: Styled<typeof BaseMenu.Item>) {
  return (
    <BaseMenu.Item
      data-slot="menu-danger-item"
      className={cn(row, "text-danger-subtle-foreground data-highlighted:bg-danger-subtle", className)}
      {...props}
    />
  );
}

/** Turns something on or off. The menu stays open. */
export function MenuCheckboxItem({ className, children, ...props }: Styled<typeof BaseMenu.CheckboxItem>) {
  return (
    <BaseMenu.CheckboxItem data-slot="menu-item" className={cn(item, className)} {...props}>
      <BaseMenu.CheckboxItemIndicator data-slot="menu-check" keepMounted className="opacity-0 transition-control data-checked:opacity-100">
        <Check aria-hidden />
      </BaseMenu.CheckboxItemIndicator>
      {children}
    </BaseMenu.CheckboxItem>
  );
}

/** One choice out of a few. Give it a `MenuGroupLabel`. */
export function MenuRadioGroup<TValue>(props: BaseMenu.RadioGroup.Props<TValue>) {
  return <BaseMenu.RadioGroup data-slot="menu-group" {...props} />;
}

export function MenuRadioItem({ className, children, ...props }: Styled<typeof BaseMenu.RadioItem>) {
  return (
    <BaseMenu.RadioItem data-slot="menu-item" className={cn(item, className)} {...props}>
      <BaseMenu.RadioItemIndicator data-slot="menu-check" keepMounted className="opacity-0 transition-control data-checked:opacity-100">
        <Check aria-hidden />
      </BaseMenu.RadioItemIndicator>
      {children}
    </BaseMenu.RadioItem>
  );
}

export function MenuGroup(props: ComponentProps<typeof BaseMenu.Group>) {
  return <BaseMenu.Group data-slot="menu-group" {...props} />;
}

export function MenuGroupLabel({ className, ...props }: Styled<typeof BaseMenu.GroupLabel>) {
  return (
    <BaseMenu.GroupLabel
      data-slot="menu-group-label"
      className={cn("px-inset-sm pt-2 pb-1 text-caption-md text-muted-foreground", className)}
      {...props}
    />
  );
}

export function MenuSeparator({ className, ...props }: Styled<typeof BaseMenu.Separator>) {
  return <BaseMenu.Separator data-slot="menu-separator" className={cn("-mx-1 my-1 border-border border-t-thin", className)} {...props} />;
}

/** Only shows the keys. The item needs `aria-keyshortcuts`, and the page has to listen for them. */
export function MenuShortcut({ className, ...props }: ComponentProps<"span">) {
  return (
    <span
      data-slot="menu-shortcut"
      aria-hidden
      className={cn("ms-auto ps-inset-lg text-caption-md whitespace-nowrap text-muted-foreground in-data-highlighted:text-inherit", className)}
      {...props}
    />
  );
}

export function MenuSub(props: ComponentProps<typeof BaseMenu.SubmenuRoot>) {
  return <BaseMenu.SubmenuRoot {...props} />;
}

export function MenuSubTrigger({ className, children, ...props }: Styled<typeof BaseMenu.SubmenuTrigger>) {
  return (
    <BaseMenu.SubmenuTrigger data-slot="menu-item" className={cn(item, className)} {...props}>
      {children}
      <ChevronRight aria-hidden className="ms-auto rtl:-scale-x-100" />
    </BaseMenu.SubmenuTrigger>
  );
}

export function MenuSubContent({ className, ...props }: Styled<typeof BaseMenu.Popup>) {
  return (
    <BaseMenu.Portal>
      {/* The first item lines up with the one that opened it. */}
      <BaseMenu.Positioner className="z-dropdown" side="inline-end" align="start" sideOffset={8} alignOffset={-5} collisionPadding={8}>
        <BaseMenu.Popup data-slot="menu" className={cn(popup, className)} {...props} />
      </BaseMenu.Positioner>
    </BaseMenu.Portal>
  );
}
