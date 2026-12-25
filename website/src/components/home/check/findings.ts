/** A finding as the checker reports it. */
export type Finding = {
  rule: string;
  level: "block" | "warn";
  line: number;
  column: number;
  found: string;
  message: string;
  wcag?: string;
  fix?: { by: "trueline" | "agent" | "person"; replace?: string };
};

export type Mark = { finding: Finding; start: number; end: number };

/** Finds the piece of code that each finding is about. */
export function marks(source: string, findings: Finding[]): Mark[] {
  const starts = [0];
  for (let i = 0; i < source.length; i++) if (source[i] === "\n") starts.push(i + 1);
  return findings
    .map((finding) => {
      const start = (starts[finding.line - 1] ?? 0) + finding.column - 1;
      const rest = source.slice(start);
      const length = rest.startsWith(finding.found) ? finding.found.length : (rest.match(/^<?[^\s"'`>]+/)?.[0].length ?? 1);
      return { finding, start, end: start + length };
    })
    .sort((a, b) => a.start - b.start || a.end - b.end);
}

/** Puts the suggested class in place of the one that was found. */
export function fix(source: string, list: Mark[]) {
  return list
    .filter((m) => m.finding.fix?.replace && source.startsWith(m.finding.found, m.start))
    .sort((a, b) => b.start - a.start)
    .reduce((text, m) => text.slice(0, m.start) + m.finding.fix!.replace + text.slice(m.end), source);
}
