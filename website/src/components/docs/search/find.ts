export type Entry = { path: string; hash?: string; kind: "page" | "section" | "component" | "editor"; title: string; page?: string; text: string };

/** How well an entry fits, where more is better and 0 is not at all. Titles count most, then how often the text says it. */
function fit({ title, page, text }: Entry, query: string) {
  const [name, body] = [title.toLowerCase(), text.toLowerCase()];
  if (name === query) return 1000;
  if (name.startsWith(query)) return 900;
  if (name.includes(` ${query}`)) return 800;
  if (name.includes(query)) return 700;
  const words = query.split(/\s+/);
  const often = body.split(query).length - 1;
  if (often === 0 && !words.every((word) => name.includes(word) || body.includes(word))) return 0;
  // "Dark mode" is mostly about the page called "Themes and other modes".
  const near = words.some((word) => word.length > 2 && `${name} ${page?.toLowerCase()}`.includes(word));
  return 1 + Math.min(often, 99) + (near ? 100 : 0);
}

/** The entries of one kind that fit, best first. */
export function find(entries: Entry[], query: string, most: number) {
  const wanted = query.trim().toLowerCase();
  const found = entries.map((entry) => ({ entry, fit: wanted ? fit(entry, wanted) : 1 })).filter((f) => f.fit > 0);
  found.sort((a, b) => b.fit - a.fit);
  return { best: found[0]?.fit ?? 0, entries: found.slice(0, most).map((f) => f.entry) };
}
