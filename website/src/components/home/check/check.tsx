"use client";

import { useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Tabs, TabsList, TabsTab } from "@/components/ui/tabs";
import { cn } from "@/lib/trueline";
import "./check.css";
import { CodeField } from "./code-field";
import { type Finding, fix, marks } from "./findings";
import { SAMPLES } from "./samples";
import { useChecker } from "./use-checker";

export function Check() {
  const section = useRef<HTMLElement>(null);
  const [sample, setSample] = useState<(typeof SAMPLES)[number]>(SAMPLES[0]);
  const [source, setSource] = useState<string>(sample.source);
  const [active, setActive] = useState<number>();
  const { result, ready, failed } = useChecker(section, sample.file, source);
  // Marks belong to the text that was checked. While a newer text is being checked they would be in the wrong place.
  const found = useMemo(() => (result.source === source ? marks(source, result.findings) : []), [source, result]);
  const fixable = found.filter((m) => m.finding.fix?.replace);

  function open(name: string) {
    const next = SAMPLES.find((s) => s.name === name)!;
    setSample(next);
    setSource(next.source);
    setActive(undefined);
  }

  return (
    <section ref={section} className="py-section">
      <div className="mx-auto flex max-w-wide flex-col gap-16 px-gutter">
        <div className="grid gap-x-16 gap-y-stack-lg lg:grid-cols-[1.35fr_1fr]">
          <h2 className="max-w-[15ch] text-balance text-display-md">Drift is caught while it is small</h2>
          <p className="max-w-reading self-end text-pretty text-body-lg text-muted-foreground">
            The checker compares your code with your tokens, your contracts and WCAG 2.2. This is the real one, running on this page. Change
            the code and it answers.
          </p>
        </div>

        <div className="overflow-hidden rounded-card border border-thin border-foreground">
          <div className="flex flex-wrap items-end justify-between gap-gutter border-b-thin border-border px-inset-card pt-inset-md">
            <Tabs value={sample.name} onValueChange={open}>
              <TabsList aria-label="Sample to check">
                {SAMPLES.map(({ name }) => (
                  <TabsTab key={name} value={name}>
                    {name}
                  </TabsTab>
                ))}
              </TabsList>
            </Tabs>
            <Button size="sm" className="mb-2" disabled={fixable.length === 0} onClick={() => setSource(fix(source, fixable))}>
              {fixable.length > 0 ? `Use the suggestions (${fixable.length})` : ready ? "Nothing to replace" : "Use the suggestions"}
            </Button>
          </div>
          <div className="grid lg:grid-cols-[1.35fr_1fr]">
            <CodeField
              label={`Code to check, ${sample.file}`}
              value={source}
              marks={found}
              active={active === undefined ? undefined : found[active]}
              onChange={setSource}
            />
            <div className="flex min-w-0 flex-col border-border max-lg:border-t-thin lg:h-112 lg:border-s-thin">
              <ol className="min-h-0 flex-1 overflow-y-auto" tabIndex={0} aria-label="What the checker found">
                {found.map(({ finding, start, end }, i) => (
                  <li
                    key={`${finding.rule}-${start}`}
                    className="flex flex-wrap items-start justify-between gap-x-gutter gap-y-2 border-b-thin border-border px-inset-card py-inset-cell"
                    onPointerEnter={() => setActive(i)}
                    onPointerLeave={() => setActive(undefined)}
                  >
                    <Explanation finding={finding} />
                    {finding.fix?.replace && (
                      <Button
                        variant="secondary"
                        size="sm"
                        className="font-mono"
                        aria-label={`Replace ${finding.found} with ${finding.fix.replace}`}
                        onFocus={() => setActive(i)}
                        onBlur={() => setActive(undefined)}
                        onClick={() => setSource(fix(source, [{ finding, start, end }]))}
                      >
                        {finding.fix.replace}
                      </Button>
                    )}
                  </li>
                ))}
              </ol>
              <p role="status" className="border-t-thin border-border px-inset-card py-inset-cell text-pretty text-label-md">
                {failed ? "The checker did not load. Reload the page to try again." : ready ? answer(result) : "The checker is loading."}
              </p>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}

function answer({ findings, ms, error }: { findings: Finding[]; ms: number; error?: string }) {
  if (error) return error;
  if (findings.length === 0) return `Everything here follows the design system. Checked in ${ms.toFixed(0)} ms.`;
  const blocking = findings.filter((f) => f.level === "block").length;
  const rest = findings.length - blocking;
  const parts = [blocking && `${blocking} ${blocking === 1 ? "stops" : "stop"} the check`, rest && `${rest} worth a look`];
  return `${parts.filter(Boolean).join(", ")}. Checked in ${ms.toFixed(0)} ms.`;
}

function Explanation({ finding }: { finding: Finding }) {
  return (
    <p className="min-w-0 flex-1 basis-52 py-1 text-body-sm">
      <span className={cn("font-semibold", finding.level === "block" ? "text-danger-subtle-foreground" : "text-muted-foreground")}>
        Line {finding.line}
        {finding.level === "warn" && ", worth a look"}
        {": "}
      </span>
      {finding.message.split("`").map((part, i) => (i % 2 ? <code key={i} className="code-inline">{part}</code> : part))}
    </p>
  );
}
