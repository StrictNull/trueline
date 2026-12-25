"use client";

import { type ReactNode, useRef } from "react";
import type { Mark } from "./findings";

type Props = { label: string; value: string; marks: Mark[]; active?: Mark; onChange: (value: string) => void };

const text = "whitespace-pre p-inset-card text-code-md";

/** A plain text field with the marks drawn behind the letters. */
export function CodeField({ label, value, marks, active, onChange }: Props) {
  const paper = useRef<HTMLPreElement>(null);
  return (
    <div className="relative grid min-w-0 overflow-hidden">
      <pre ref={paper} aria-hidden className={`${text} col-start-1 row-start-1 overflow-hidden`}>
        {draw(value, marks, active)}
        {"\n"}
      </pre>
      <textarea
        aria-label={label}
        value={value}
        spellCheck={false}
        autoCapitalize="off"
        autoComplete="off"
        onChange={(e) => onChange(e.target.value)}
        onScroll={(e) => {
          paper.current!.scrollLeft = e.currentTarget.scrollLeft;
          paper.current!.scrollTop = e.currentTarget.scrollTop;
        }}
        className={`${text} code-field-input col-start-1 row-start-1 resize-none overflow-auto bg-ghost outline-none focus-visible:outline-focus focus-visible:-outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid`}
      />
    </div>
  );
}

function draw(source: string, marks: Mark[], active?: Mark) {
  const out: ReactNode[] = [];
  let at = 0;
  for (const mark of marks) {
    // Two findings about the same letters share one mark.
    if (mark.start < at) continue;
    out.push(source.slice(at, mark.start));
    out.push(
      <mark key={mark.start} data-level={mark.finding.level} data-active={active?.start === mark.start || undefined} className="code-mark">
        {source.slice(mark.start, mark.end)}
      </mark>,
    );
    at = mark.end;
  }
  out.push(source.slice(at));
  return out;
}
