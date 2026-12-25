"use client";

import { Select as BaseSelect } from "@base-ui/react/select";
import { type VariantProps, cva } from "class-variance-authority";
import { Check, ChevronDown } from "lucide-react";
import type { ComponentProps } from "react";
import { cn, popupHome } from "@/lib/trueline";

/** Pass `items` with a value and a label for each option, so the chosen one shows its label. */
export function Select<TValue, TMultiple extends boolean | undefined = false>(props: BaseSelect.Root.Props<TValue, TMultiple>) {
  return <BaseSelect.Root {...props} />;
}

const selectVariants = cva(
  [
    "flex w-full min-w-0 cursor-pointer select-none items-center justify-between gap-inline-sm whitespace-nowrap",
    "rounded-control border border-thin border-input bg-field font-regular text-foreground transition-control",
    "not-data-disabled:hover:bg-muted data-popup-open:bg-muted data-readonly:border-border data-readonly:bg-muted aria-invalid:border-danger",
    "outline-none focus-visible:outline-focus focus-visible:outline-offset-0 focus-visible:outline-ring focus-visible:outline-solid",
    "data-disabled:cursor-not-allowed data-disabled:opacity-disabled",
    "pointer-coarse:min-h-target-touch pointer-coarse:text-label-lg",
  ],
  {
    variants: {
      size: {
        sm: "h-control-sm px-inset-sm text-label-sm [&_svg]:size-icon-sm",
        md: "h-control-md px-inset-md text-label-md [&_svg]:size-icon-md",
        lg: "h-control-lg px-inset-lg text-label-lg [&_svg]:size-icon-lg",
      },
    },
    defaultVariants: { size: "md" },
  },
);

export type SelectTriggerProps = Omit<ComponentProps<typeof BaseSelect.Trigger>, "className"> &
  VariantProps<typeof selectVariants> & { className?: string };

export function SelectTrigger({ size, className, children, ...props }: SelectTriggerProps) {
  return (
    <BaseSelect.Trigger data-slot="select" className={cn(selectVariants({ size }), className)} {...props}>
      {children}
      <BaseSelect.Icon data-slot="select-icon" className="shrink-0 text-muted-foreground in-data-readonly:hidden">
        <ChevronDown aria-hidden />
      </BaseSelect.Icon>
    </BaseSelect.Trigger>
  );
}

export type SelectValueProps = Omit<ComponentProps<typeof BaseSelect.Value>, "className"> & { className?: string };

export function SelectValue({ className, ...props }: SelectValueProps) {
  return (
    <BaseSelect.Value
      data-slot="select-value"
      className={cn("min-w-0 flex-1 truncate text-start data-placeholder:text-muted-foreground", className)}
      {...props}
    />
  );
}

export type SelectContentProps = Omit<ComponentProps<typeof BaseSelect.Popup>, "className"> & { className?: string };

export function SelectContent({ className, children, ...props }: SelectContentProps) {
  return (
    <BaseSelect.Portal container={popupHome}>
      <BaseSelect.Positioner sideOffset={4} alignItemWithTrigger={false} className="z-dropdown outline-none">
        <BaseSelect.Popup
          data-slot="select-popup"
          className={cn(
            "min-w-(--anchor-width) max-w-(--available-width) origin-(--transform-origin) overflow-hidden rounded-overlay border border-thin border-border",
            "bg-popover text-popover-foreground shadow-overlay outline-none",
            "transition-overlay data-ending-style:scale-95 data-ending-style:opacity-0 data-starting-style:scale-95 data-starting-style:opacity-0",
            className,
          )}
          {...props}
        >
          <BaseSelect.List className="max-h-[calc(min(var(--available-height),var(--spacing)*80))] scroll-py-1 overflow-y-auto p-1 outline-none">
            {children}
          </BaseSelect.List>
        </BaseSelect.Popup>
      </BaseSelect.Positioner>
    </BaseSelect.Portal>
  );
}

export type SelectItemProps = Omit<ComponentProps<typeof BaseSelect.Item>, "className"> & { className?: string };

export function SelectItem({ className, children, ...props }: SelectItemProps) {
  return (
    <BaseSelect.Item
      data-slot="select-item"
      className={cn(
        "flex min-h-control-sm cursor-default select-none items-center gap-inline-md py-1 text-body-sm transition-none",
        // Corners follow the popup, and the text lines up with the text in the closed select.
        "rounded-[calc(var(--radius-overlay)-var(--spacing))] px-[calc(var(--spacing-inset-md)-var(--spacing))]",
        "data-highlighted:bg-accent data-highlighted:text-accent-foreground data-disabled:opacity-disabled pointer-coarse:min-h-target-touch",
        "outline-none focus-visible:-outline-offset-2 focus-visible:outline-focus focus-visible:outline-ring focus-visible:outline-solid",
        className,
      )}
      {...props}
    >
      <BaseSelect.ItemText className="min-w-0 flex-1">{children}</BaseSelect.ItemText>
      <BaseSelect.ItemIndicator keepMounted data-slot="select-item-indicator" className="shrink-0 not-data-[selected]:invisible">
        <Check aria-hidden className="size-icon-md" />
      </BaseSelect.ItemIndicator>
    </BaseSelect.Item>
  );
}

export type SelectGroupProps = ComponentProps<typeof BaseSelect.Group>;

/** Options that belong together, under a `SelectLabel`. */
export function SelectGroup(props: SelectGroupProps) {
  return <BaseSelect.Group {...props} />;
}

export type SelectLabelProps = Omit<ComponentProps<typeof BaseSelect.GroupLabel>, "className"> & { className?: string };

export function SelectLabel({ className, ...props }: SelectLabelProps) {
  return (
    <BaseSelect.GroupLabel
      data-slot="select-group-label"
      className={cn(
        "select-none px-[calc(var(--spacing-inset-md)-var(--spacing))] pt-2 pb-1 text-caption-md text-muted-foreground",
        className,
      )}
      {...props}
    />
  );
}

export type SelectSeparatorProps = Omit<ComponentProps<typeof BaseSelect.Separator>, "className"> & { className?: string };

export function SelectSeparator({ className, ...props }: SelectSeparatorProps) {
  return <BaseSelect.Separator data-slot="select-separator" className={cn("-mx-1 my-1 h-px bg-border", className)} {...props} />;
}
