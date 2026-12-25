"use client";

import { Check, Copy } from "lucide-react";
import { type ComponentProps, useRef, useState } from "react";
import { cn } from "@/lib/trueline";
import "./docs.css";

type Props = ComponentProps<"pre"> & { /** Shown above the code, such as a file name. */ title?: string; /** Highlighted HTML from `?code`. */ html?: string };

/** The code scrolls sideways, also with the keyboard. The second list says the same for a <pre> inside. */
const LOOK =
  "docs-scroll overflow-x-auto rounded-s-card py-inset-md ps-inset-md text-code-md outline-none focus-visible:outline-focus focus-visible:-outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid";
const CHILD =
  "[&>pre]:overflow-x-auto [&>pre]:rounded-s-card [&>pre]:py-inset-md [&>pre]:ps-inset-md [&>pre]:text-code-md [&>pre]:outline-none [&>pre]:focus-visible:outline-focus [&>pre]:focus-visible:-outline-offset-2 [&>pre]:focus-visible:outline-ring [&>pre]:focus-visible:outline-solid";

export function CodeBlock({ title, html, className, children, style: _, ...props }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [copied, setCopied] = useState(false);
  const Icon = copied ? Check : Copy;
  const copy = async () => {
    await navigator.clipboard.writeText(box.current?.querySelector("pre")?.textContent?.trimEnd() ?? "");
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };
  return (
    <div ref={box} className={cn("code relative mt-6 [--ground:var(--card)] overflow-hidden rounded-card border border-thin border-border bg-card", className)}>
      {title && <p className="border-b-thin border-border px-inset-md py-2 text-label-sm text-muted-foreground">{title}</p>}
      <button
        type="button"
        aria-label={copied ? "Copied" : "Copy the code"}
        onClick={copy}
        className={cn(
          "absolute end-2 z-1 grid size-control-sm cursor-pointer place-items-center rounded-control bg-card text-muted-foreground transition-control hover:bg-accent hover:text-accent-foreground",
          "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
          title ? "top-11" : "top-2",
        )}
      >
        <Icon aria-hidden className="size-icon-md" />
      </button>
      {html ? (
        // The highlighter makes the <pre> focusable itself.
        <div className={cn("docs-code me-12", CHILD)} dangerouslySetInnerHTML={{ __html: html }} />
      ) : (
        <pre className={cn("me-12", LOOK)} {...props} tabIndex={0}>
          {children}
        </pre>
      )}
    </div>
  );
}
