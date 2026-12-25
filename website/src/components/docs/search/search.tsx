"use client";

import { Search as SearchIcon } from "lucide-react";
import { type ComponentType, type MouseEvent, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/kbd";
import { cn } from "@/lib/trueline";
import type { SearchDialogProps } from "./dialog";

const LABEL = "Search the documentation";
const never = () => () => {};
const isApple = () => /Mac|iPhone|iPad/.test(navigator.platform);

/** Only the button and the shortcut. The window comes when someone asks for it, so it costs the page nothing. */
export function Search() {
  const [open, setOpen] = useState(false);
  const [Dialog, setDialog] = useState<ComponentType<SearchDialogProps>>();
  const loading = useRef(false);
  const change = (next: boolean) => {
    setOpen(next);
    if (!next || Dialog || loading.current) return;
    loading.current = true;
    import("./dialog")
      .then(({ default: Loaded }) => setDialog(() => Loaded), () => setOpen(false))
      .finally(() => (loading.current = false));
  };
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() !== "k" || !(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return;
      event.preventDefault();
      change(!open);
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  });
  // The server does not know which computer this is, so it writes Ctrl first.
  const apple = useSyncExternalStore(never, isApple, () => false);

  const shared = {
    "aria-haspopup": "dialog",
    "aria-expanded": open,
    "aria-keyshortcuts": "Control+K Meta+K",
    onClick: (event: MouseEvent<HTMLButtonElement>) => {
      // Safari does not focus a button that is clicked, and the focus has to come back here.
      event.currentTarget.focus();
      change(true);
    },
  } as const;
  return (
    <>
      <button
        type="button"
        {...shared}
        className={cn(
          "inline-flex h-control-md w-44 cursor-pointer select-none items-center gap-inline-sm rounded-control border border-thin border-input bg-field px-inset-sm text-start text-body-sm text-muted-foreground max-md:hidden",
          "transition-control hover:bg-accent hover:text-accent-foreground pointer-coarse:min-h-target-touch",
          "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
        )}
      >
        <SearchIcon aria-hidden className="size-icon-md shrink-0" />
        <span className="min-w-0 flex-1 truncate">Search</span>
        <span aria-hidden className="flex gap-0.5">
          <Kbd>{apple ? "⌘" : "Ctrl"}</Kbd>
          <Kbd>K</Kbd>
        </span>
      </button>
      <Button variant="ghost" iconOnly aria-label={LABEL} {...shared} className="-mx-2 md:hidden">
        <SearchIcon aria-hidden />
      </Button>
      {Dialog && <Dialog label={LABEL} open={open} onOpenChange={change} />}
    </>
  );
}
