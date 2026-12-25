"use client";

import { Autocomplete } from "@base-ui/react/autocomplete";
import { Dialog } from "@base-ui/react/dialog";
import { Search } from "lucide-react";
import { type ComponentProps, type ReactNode, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { cn, popupHome } from "@/lib/trueline";
import { Kbd } from "@/components/ui/kbd";

export type CommandItem = {
  /** Must be different for every item. */
  id: string;
  label: string;
  icon?: ReactNode;
  /** Shown at the end: a date, a status or a shortcut. */
  detail?: ReactNode;
  /** Other words people may search for. */
  keywords?: string[];
  disabled?: boolean;
  onSelect: () => void;
};

export type CommandGroup = { label: string; items: CommandItem[] };

export type CommandProps = {
  groups: CommandGroup[];
  /** What it searches: "Search events, orders and guests". Names the window and the field. */
  label: string;
  /** Opens and closes it together with Ctrl, or Command on a Mac. `null` for none. */
  shortcut?: string | null;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  emptyText?: string;
  closeLabel?: string;
  className?: string;
  /** Usually a `CommandTrigger`. */
  children?: ReactNode;
};

const text = (item: CommandItem) => item.label;

export function Command({
  groups,
  label,
  shortcut = "k",
  open: controlled,
  onOpenChange,
  emptyText = "Nothing found. Try another word.",
  closeLabel = "Close",
  className,
  children,
}: CommandProps) {
  const [own, setOwn] = useState(false);
  const open = controlled ?? own;
  const input = useRef<HTMLInputElement>(null);
  const { contains } = Autocomplete.useFilter();
  const setOpen = (next: boolean) => {
    setOwn(next);
    onOpenChange?.(next);
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() !== shortcut || !(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return;
      event.preventDefault();
      setOpen(!open);
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  });

  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      {children}
      <Dialog.Portal container={popupHome} className="relative z-modal">
        <Dialog.Backdrop
          data-slot="command-backdrop"
          className="fixed inset-0 bg-scrim transition-overlay data-ending-style:opacity-0 data-ending-style:duration-fast data-starting-style:opacity-0"
        />
        <Dialog.Viewport className="fixed inset-0 flex items-start justify-center p-4 sm:pt-24">
          <Dialog.Popup
            data-slot="command"
            initialFocus={input}
            className={cn(
              "flex max-h-full w-full max-w-form flex-col overflow-hidden rounded-overlay border border-thin border-border bg-popover text-popover-foreground shadow-modal",
              "transition-overlay data-ending-style:scale-95 data-ending-style:opacity-0 data-ending-style:duration-fast data-starting-style:scale-95 data-starting-style:opacity-0",
              className,
            )}
          >
            <Dialog.Title className="sr-only">{label}</Dialog.Title>
            <Autocomplete.Root
              inline
              open
              items={groups}
              autoHighlight="always"
              keepHighlight
              itemToStringValue={text}
              filter={(item: CommandItem, query) => [item.label, ...(item.keywords ?? [])].some((words) => contains(words, query))}
            >
              <div data-slot="command-search" className="flex shrink-0 items-center gap-inline-md border-border border-b-thin px-inset-md">
                <Search aria-hidden data-slot="command-search-icon" className="size-icon-md shrink-0 text-muted-foreground" />
                <Autocomplete.Input
                  ref={input}
                  data-slot="command-input"
                  aria-label={label}
                  placeholder={label}
                  // The field always has focus while the window is open, and the text cursor shows it.
                  className="h-control-lg min-w-0 flex-1 border-0 bg-popover p-0 text-body-md text-popover-foreground outline-none! placeholder:text-muted-foreground focus-visible:[box-shadow:none]! pointer-coarse:min-h-target-touch"
                />
                <Dialog.Close
                  data-slot="command-close"
                  className="inline-flex min-h-target-min cursor-pointer items-center rounded-sm outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid pointer-coarse:min-h-target-touch pointer-coarse:min-w-target-touch pointer-coarse:justify-center"
                >
                  <span className="sr-only">{closeLabel} </span>
                  <Kbd>Esc</Kbd>
                </Dialog.Close>
              </div>
              <Autocomplete.Empty data-slot="command-empty" className="text-center text-body-sm text-muted-foreground">
                <p className="px-inset-md py-stack-lg">{emptyText}</p>
              </Autocomplete.Empty>
              <Autocomplete.List
                data-slot="command-list"
                className="max-h-96 min-h-0 scroll-py-1.5 overflow-y-auto overscroll-contain p-1.5 outline-none data-empty:p-0"
              >
                {(group: CommandGroup) => (
                  <Autocomplete.Group key={group.label} items={group.items} data-slot="command-group" className="not-first:pt-stack-sm">
                    <Autocomplete.GroupLabel
                      data-slot="command-group-label"
                      className="px-inset-sm py-1.5 text-caption-md text-muted-foreground"
                    >
                      {group.label}
                    </Autocomplete.GroupLabel>
                    <Autocomplete.Collection>
                      {(item: CommandItem) => (
                        <Autocomplete.Item
                          key={item.id}
                          value={item}
                          disabled={item.disabled}
                          data-slot="command-item"
                          onClick={() => {
                            setOpen(false);
                            item.onSelect();
                          }}
                          className={cn(
                            "flex min-h-control-md cursor-pointer select-none items-center gap-inline-md px-inset-sm py-1 text-body-sm pointer-coarse:min-h-target-touch",
                            // Follows the corner of the window, minus the space around the list.
                            "rounded-[calc(var(--radius-overlay)-var(--spacing)*1.5)]",
                            "outline-none data-highlighted:bg-accent data-highlighted:text-accent-foreground",
                            // High contrast mode removes the background.
                            "forced-colors:data-highlighted:-outline-offset-2 forced-colors:data-highlighted:outline-focus forced-colors:data-highlighted:outline-solid",
                            "data-disabled:cursor-not-allowed data-disabled:opacity-disabled",
                            "[&_svg]:size-icon-md [&_svg]:shrink-0",
                          )}
                        >
                          {item.icon && <span className="text-muted-foreground in-data-highlighted:text-inherit">{item.icon}</span>}
                          <span className="min-w-0 flex-1 truncate">{item.label}</span>
                          {item.detail && (
                            <span data-slot="command-detail" className="shrink-0 text-caption-md text-muted-foreground in-data-highlighted:text-inherit">
                              {item.detail}
                            </span>
                          )}
                        </Autocomplete.Item>
                      )}
                    </Autocomplete.Collection>
                  </Autocomplete.Group>
                )}
              </Autocomplete.List>
            </Autocomplete.Root>
          </Dialog.Popup>
        </Dialog.Viewport>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

const never = () => () => {};
const isApple = () => /Mac|iPhone|iPad/.test(navigator.platform);

export type CommandTriggerProps = Omit<ComponentProps<typeof Dialog.Trigger>, "className"> & {
  className?: string;
  /** The same key as on `Command`. */
  shortcut?: string;
};

/** Looks like a search field, and shows the shortcut. */
export function CommandTrigger({ shortcut = "k", className, children, ...props }: CommandTriggerProps) {
  // The server does not know which computer this is, so it writes Ctrl first.
  const apple = useSyncExternalStore(never, isApple, () => false);
  return (
    <Dialog.Trigger
      data-slot="command-trigger"
      aria-keyshortcuts={`Control+${shortcut.toUpperCase()} Meta+${shortcut.toUpperCase()}`}
      className={cn(
        "inline-flex h-control-md w-full max-w-64 cursor-pointer select-none items-center gap-inline-sm rounded-control border border-thin border-input bg-field px-inset-sm text-start text-body-sm text-muted-foreground",
        "transition-control hover:bg-accent hover:text-accent-foreground pointer-coarse:min-h-target-touch",
        "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
        className,
      )}
      {...props}
    >
      <Search aria-hidden className="size-icon-md shrink-0" />
      <span className="min-w-0 flex-1 truncate">{children}</span>
      <span aria-hidden className="flex gap-0.5">
        <Kbd>{apple ? "⌘" : "Ctrl"}</Kbd>
        <Kbd>{shortcut.toUpperCase()}</Kbd>
      </span>
    </Dialog.Trigger>
  );
}
