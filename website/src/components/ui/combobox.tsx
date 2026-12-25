"use client";

import { Combobox as BaseCombobox } from "@base-ui/react/combobox";
import { cva, type VariantProps } from "class-variance-authority";
import { Check, ChevronDown, X } from "lucide-react";
import { type ComponentProps, type ReactNode, useId } from "react";
import { cn, popupHome } from "@/lib/trueline";

/** Give each item a `value` and a `label`, or say how to read them with `itemToStringLabel`. */
export function Combobox<TValue, TMultiple extends boolean | undefined = false, TItem = TValue>(
  props: BaseCombobox.Root.Props<TValue, TMultiple, TItem>,
) {
  return <BaseCombobox.Root {...props} />;
}

const comboboxVariants = cva(
  [
    "flex w-full min-w-0 cursor-text items-center rounded-control border border-thin border-input bg-field font-regular text-foreground",
    "transition-control data-invalid:border-danger data-readonly:border-border data-readonly:bg-muted data-disabled:cursor-not-allowed data-disabled:opacity-disabled",
    "outline-none has-[input:focus-visible]:outline-focus has-[input:focus-visible]:outline-offset-0 has-[input:focus-visible]:outline-ring has-[input:focus-visible]:outline-solid",
    "pointer-coarse:min-h-target-touch pointer-coarse:text-label-lg",
  ],
  {
    variants: {
      size: {
        sm: "min-h-control-sm ps-inset-sm text-label-sm *:data-[slot=combobox-toggle]:pe-inset-sm [&_svg]:size-icon-sm",
        md: "min-h-control-md ps-inset-md text-label-md *:data-[slot=combobox-toggle]:pe-inset-md [&_svg]:size-icon-md",
        lg: "min-h-control-lg ps-inset-lg text-label-lg *:data-[slot=combobox-toggle]:pe-inset-lg [&_svg]:size-icon-lg",
      },
    },
    defaultVariants: { size: "md" },
  },
);

// The frame shows the box and the focus, also in an app that gives every field its own.
const input =
  "min-w-0 flex-1 border-0 bg-transparent p-0 text-inherit outline-none! placeholder:text-muted-foreground focus-visible:[box-shadow:none]! disabled:cursor-not-allowed";

/** Escape closes the list. A second press would remove everything that was chosen, so it does nothing. */
const keepValue: ComponentProps<typeof BaseCombobox.Input>["onKeyDown"] = (event) => {
  if (event.key === "Escape" && event.currentTarget.getAttribute("aria-expanded") === "false") event.preventBaseUIHandler();
};

type InputProps = Omit<ComponentProps<typeof BaseCombobox.Input>, "className" | "size" | "children"> &
  VariantProps<typeof comboboxVariants> & { openLabel?: string; className?: string };

function Toggle({ label }: { label: string }) {
  const id = useId();
  return (
    <BaseCombobox.Trigger
      id={id}
      data-slot="combobox-toggle"
      aria-label={label}
      // Points at its own name. Otherwise it gets the name of the field.
      aria-labelledby={id}
      className="flex shrink-0 cursor-pointer items-center self-stretch ps-2 text-muted-foreground transition-control hover:text-foreground data-disabled:cursor-not-allowed in-data-readonly:hidden"
    >
      <ChevronDown aria-hidden />
    </BaseCombobox.Trigger>
  );
}

export type ComboboxInputProps = InputProps & { clearLabel?: string; clearable?: boolean };

/** For one value. */
export function ComboboxInput({
  size,
  className,
  openLabel = "Show options",
  clearLabel = "Clear",
  clearable = true,
  ...props
}: ComboboxInputProps) {
  return (
    <BaseCombobox.InputGroup data-slot="combobox" className={cn(comboboxVariants({ size }), className)}>
      <BaseCombobox.Input data-slot="combobox-input" className={cn(input, "self-stretch")} onKeyDown={keepValue} {...props} />
      {clearable && (
        <BaseCombobox.Clear
          data-slot="combobox-clear"
          aria-label={clearLabel}
          className="grid size-target-min shrink-0 cursor-pointer place-items-center text-muted-foreground transition-control hover:text-foreground in-data-readonly:hidden"
        >
          <X aria-hidden />
        </BaseCombobox.Clear>
      )}
      <Toggle label={openLabel} />
    </BaseCombobox.InputGroup>
  );
}

export type ComboboxChipsProps<TItem> = InputProps & { children: (item: TItem) => ReactNode };

/** For several values. Shows a `ComboboxChip` for each, then the input. */
export function ComboboxChips<TItem>({
  size,
  className,
  openLabel = "Show options",
  placeholder,
  children,
  ...props
}: ComboboxChipsProps<TItem>) {
  return (
    <BaseCombobox.InputGroup data-slot="combobox" className={cn(comboboxVariants({ size }), className)}>
      <BaseCombobox.Value>
        {(items: TItem[]) => (
          <BaseCombobox.Chips className={cn("flex min-w-0 flex-1 flex-wrap items-center gap-1 py-1", items.length > 0 && "-ms-1")}>
            {items.map(children)}
            <BaseCombobox.Input
              data-slot="combobox-input"
              placeholder={items.length > 0 ? undefined : placeholder}
              className={cn(input, "min-h-target-min min-w-16")}
              onKeyDown={keepValue}
              {...props}
            />
          </BaseCombobox.Chips>
        )}
      </BaseCombobox.Value>
      <Toggle label={openLabel} />
    </BaseCombobox.InputGroup>
  );
}

export type ComboboxChipProps = Omit<ComponentProps<typeof BaseCombobox.Chip>, "className"> & {
  removeLabel?: string;
  className?: string;
};

export function ComboboxChip({ removeLabel = "Remove", className, children, ...props }: ComboboxChipProps) {
  const id = useId();
  return (
    <BaseCombobox.Chip
      data-slot="combobox-chip"
      className={cn(
        "flex min-h-target-min max-w-full cursor-default items-center rounded-[calc(var(--radius-control)-var(--spacing))] bg-muted ps-2 text-foreground data-readonly:bg-field data-readonly:pe-2",
        "outline-none focus-visible:outline-focus focus-visible:outline-offset-0 focus-visible:outline-ring focus-visible:outline-solid",
        className,
      )}
      {...props}
    >
      <span id={id} className="truncate">
        {children}
      </span>
      <BaseCombobox.ChipRemove
        id={`${id}-remove`}
        data-slot="combobox-chip-remove"
        aria-label={removeLabel}
        // "Remove" and the text of the chip.
        aria-labelledby={`${id}-remove ${id}`}
        className="grid size-target-min shrink-0 cursor-pointer place-items-center text-muted-foreground transition-control hover:text-foreground data-disabled:cursor-not-allowed in-data-readonly:hidden"
      >
        <X aria-hidden className="size-icon-sm!" />
      </BaseCombobox.ChipRemove>
    </BaseCombobox.Chip>
  );
}

export type ComboboxContentProps = Omit<ComponentProps<typeof BaseCombobox.Popup>, "className" | "children"> &
  Pick<ComponentProps<typeof BaseCombobox.List>, "children"> & {
    /** Shown when nothing matches the search. */
    empty: ReactNode;
    className?: string;
  };

export function ComboboxContent({ empty, className, children, ...props }: ComboboxContentProps) {
  return (
    <BaseCombobox.Portal container={popupHome}>
      <BaseCombobox.Positioner sideOffset={4} className="z-dropdown outline-none">
        <BaseCombobox.Popup
          data-slot="combobox-popup"
          className={cn(
            "w-(--anchor-width) max-w-(--available-width) origin-(--transform-origin) overflow-hidden rounded-overlay border border-thin border-border",
            "bg-popover text-popover-foreground shadow-overlay outline-none",
            "transition-overlay data-ending-style:scale-95 data-ending-style:opacity-0 data-starting-style:scale-95 data-starting-style:opacity-0",
            className,
          )}
          {...props}
        >
          <BaseCombobox.Empty>
            <div data-slot="combobox-empty" className="px-inset-md py-3 text-body-sm text-muted-foreground">
              {empty}
            </div>
          </BaseCombobox.Empty>
          <BaseCombobox.List className="max-h-[calc(min(var(--available-height),var(--spacing)*80))] scroll-py-1 overflow-y-auto overscroll-contain p-1 outline-none data-empty:p-0">
            {children}
          </BaseCombobox.List>
        </BaseCombobox.Popup>
      </BaseCombobox.Positioner>
    </BaseCombobox.Portal>
  );
}

export type ComboboxItemProps = Omit<ComponentProps<typeof BaseCombobox.Item>, "className"> & { className?: string };

export function ComboboxItem({ className, children, ...props }: ComboboxItemProps) {
  return (
    <BaseCombobox.Item
      data-slot="combobox-item"
      className={cn(
        "flex min-h-control-sm cursor-default select-none items-center gap-inline-md py-1 text-body-sm outline-none",
        // Corners follow the popup, and the text lines up with the text in the input.
        "rounded-[calc(var(--radius-overlay)-var(--spacing))] px-[calc(var(--spacing-inset-md)-var(--spacing))]",
        "data-highlighted:bg-accent data-highlighted:text-accent-foreground data-disabled:opacity-disabled pointer-coarse:min-h-target-touch",
        // Windows high contrast mode removes the background, and the cursor stays in the input.
        "forced-colors:data-highlighted:-outline-offset-2 forced-colors:data-highlighted:outline-focus forced-colors:data-highlighted:outline-solid",
        className,
      )}
      {...props}
    >
      <span className="min-w-0 flex-1">{children}</span>
      <BaseCombobox.ItemIndicator keepMounted data-slot="combobox-item-indicator" className="shrink-0 not-data-[selected]:invisible">
        <Check aria-hidden className="size-icon-md" />
      </BaseCombobox.ItemIndicator>
    </BaseCombobox.Item>
  );
}
