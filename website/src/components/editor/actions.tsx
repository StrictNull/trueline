"use client";

import { Redo2, RotateCcw, Undo2 } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/kbd";
import { Tooltip, TooltipProvider } from "@/components/ui/tooltip";
import { DEFAULT_RECIPE, same } from "./recipe";
import { shuffle } from "./shuffle";
import { change, redo, undo, useEditor } from "./store";

export function Actions() {
  const past = useEditor((s) => s.past.length > 0);
  const future = useEditor((s) => s.future.length > 0);
  const fresh = useEditor((s) => same(s.recipe, DEFAULT_RECIPE));
  return (
    <div className="editor-actions flex h-16 items-center gap-1 border-t-thin border-border bg-background px-gutter">
      <Button variant="secondary" onClick={shuffle} className="me-auto">
        Shuffle
        <Kbd className="max-sm:hidden">Space</Kbd>
      </Button>
      <TooltipProvider>
        <Tool name="Undo" keys="Z" off={!past} onClick={undo}>
          <Undo2 aria-hidden />
        </Tool>
        <Tool name="Redo" keys="Shift Z" off={!future} onClick={redo}>
          <Redo2 aria-hidden />
        </Tool>
        <Tool name="Start again" off={fresh} onClick={() => change(DEFAULT_RECIPE)}>
          <RotateCcw aria-hidden />
        </Tool>
      </TooltipProvider>
    </div>
  );
}

const hasCommand = () => typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);

type ToolProps = {
  name: string;
  /** Pressed together with Command or Control. */
  keys?: string;
  off: boolean;
  onClick: () => void;
  children: ReactNode;
};

/** Stays focusable when there is nothing to do, so the focus is not lost after the last step back. */
function Tool({ name, keys, off, onClick, children }: ToolProps) {
  return (
    <Tooltip content={keys ? `${name} (${hasCommand() ? "Command" : "Control"} ${keys})` : name}>
      <Button variant="ghost" iconOnly aria-label={name} disabled={off} focusableWhenDisabled onClick={onClick}>
        {children}
      </Button>
    </Tooltip>
  );
}
