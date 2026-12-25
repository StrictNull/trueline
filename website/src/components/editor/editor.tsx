"use client";

import { useEffect } from "react";
import { Button } from "@/components/ui/button";
import { Callout, CalloutActions, CalloutDescription, CalloutTitle } from "@/components/ui/callout";
import { Actions } from "./actions";
import { Bar } from "./bar";
import { Controls } from "./controls";
import "./editor.css";
import { useKeys } from "./keys";
import { Results, VisionFilters } from "./results";
import { Stage } from "./stage";
import { dismiss, open, useEditor } from "./store";

export function Editor() {
  useEffect(() => void open(), []);
  useKeys();
  return (
    <div className="editor bg-background text-foreground">
      <Bar />
      <main id="content" className="contents">
        <h1 className="sr-only">Design editor</h1>
        <div className="editor-side">
          <Controls />
          <Results />
          <Actions />
        </div>
        <Stage />
      </main>
      <Problem />
      <VisionFilters />
    </div>
  );
}

function Problem() {
  const problem = useEditor((s) => s.problem);
  return (
    <div role="alert" className="pointer-events-none fixed inset-x-0 top-16 z-toast flex justify-center px-gutter">
      {problem && (
        <Callout status="danger" className="pointer-events-auto max-w-form shadow-overlay">
          <CalloutTitle>{problem.kind === "code" ? "This link does not hold a design" : "The editor could not start"}</CalloutTitle>
          <CalloutDescription>
            {problem.kind === "code" ? `You see the default design instead. The reason: ${problem.text}.` : "Check your connection and try again. Your choices are kept."}
          </CalloutDescription>
          <CalloutActions>
            {problem.kind === "code" ? (
              <Button size="sm" variant="secondary" onClick={dismiss}>
                Start from the default design
              </Button>
            ) : (
              <Button size="sm" variant="secondary" onClick={open}>
                Try again
              </Button>
            )}
          </CalloutActions>
        </Callout>
      )}
    </div>
  );
}
