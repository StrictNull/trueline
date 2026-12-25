"use client";

import { Check, Copy } from "lucide-react";
import { useEffect, useState } from "react";
import { cn } from "@/lib/trueline";

/** A command that copies itself when pressed. */
export function CopyCommand({ command, className, ...props }: { command: string; className?: string; tabIndex?: number }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(timer);
  }, [copied]);
  const Icon = copied ? Check : Copy;
  return (
    <button
      type="button"
      className={cn(
        "inline-flex h-control-lg cursor-pointer items-center gap-inline-md rounded-control border border-thin border-current px-inset-md text-code-md transition-control pointer-coarse:min-h-target-touch",
        "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-current focus-visible:outline-solid",
        className,
      )}
      onClick={() => navigator.clipboard.writeText(command).then(() => setCopied(true))}
      {...props}
    >
      {command}
      <Icon aria-hidden className="size-icon-md shrink-0" />
      <span className="sr-only" aria-live="polite">
        {copied ? "Copied" : "Copy"}
      </span>
    </button>
  );
}
