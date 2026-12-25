"use client";

import { useLocation } from "@tanstack/react-router";
import { Check, Copy } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";

const LABELS = { ready: "Copy as markdown", copied: "Copied", failed: "Could not copy. Try again" };

async function read(path: string) {
  const response = await fetch(`${path}.md`);
  if (!response.ok) throw new Error(`${path}.md gave ${response.status}`);
  return new Blob([await response.text()], { type: "text/plain" });
}

export function CopyMarkdown() {
  const path = useLocation({ select: (l) => l.pathname.replace(/\/$/, "") });
  const [state, setState] = useState<keyof typeof LABELS>("ready");
  const copy = async () => {
    try {
      // Safari only allows a copy that starts at once, so it gets the promise and not the text.
      await navigator.clipboard.write([new ClipboardItem({ "text/plain": read(path) })]);
      setState("copied");
    } catch {
      setState("failed");
    }
    setTimeout(() => setState("ready"), 2000);
  };
  const Icon = state === "copied" ? Check : Copy;
  return (
    <Button variant="ghost" size="sm" className="-ms-3 -mt-6 mb-2 text-muted-foreground" onClick={copy}>
      <Icon aria-hidden />
      <span aria-live="polite">{LABELS[state]}</span>
    </Button>
  );
}
