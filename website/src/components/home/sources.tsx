"use client";

import { Pause, Play } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import "./sources.css";

/** Whose published guidelines or studies the design rules quote. /docs/design-rules has the link to each. */
const SOURCES = [
  "Nielsen Norman Group",
  "Apple",
  "IBM Carbon",
  "Baymard Institute",
  "Atlassian",
  "GOV.UK",
  "WebAIM",
  "U.S. Web Design System",
  "Deque",
  "W3C",
];

export function Sources() {
  const [paused, setPaused] = useState(false);
  return (
    <section aria-labelledby="sources" className="sources flex w-full flex-col gap-stack-lg border-b-thin border-border py-16" data-paused={paused || undefined}>
      <div className="mx-auto flex w-full max-w-wide flex-wrap items-center gap-x-gutter gap-y-stack-md px-gutter">
        <h2 id="sources" className="text-heading-md">
          Design rules based on guidelines and studies from
        </h2>
        <a
          href="/docs/design-rules"
          className="inline-flex min-h-target-min items-center rounded-sm text-label-lg text-link underline underline-offset-4 outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid"
        >
          Read the sources
        </a>
        <Button
          variant="ghost"
          iconOnly
          className="sources-pause ms-auto"
          aria-label={paused ? "Let the names roll" : "Pause and show all names"}
          onClick={() => setPaused(!paused)}
        >
          {paused ? <Play aria-hidden /> : <Pause aria-hidden />}
        </Button>
      </div>
      <div
        className="sources-row text-title-md text-muted-foreground"
        data-trueline-allow="reflow, zoom, text-spacing: The names roll by, and the pause button shows all of them at once."
      >
        {[false, true].map((copy) => (
          <ul key={String(copy)} className="sources-list" aria-hidden={copy || undefined}>
            {SOURCES.map((name) => (
              <li key={name} className="whitespace-nowrap">
                {name}
              </li>
            ))}
          </ul>
        ))}
      </div>
    </section>
  );
}
