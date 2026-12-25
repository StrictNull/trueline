import { readFile } from "node:fs/promises";
import type { Plugin } from "vite";
import { highlighter } from "./highlight.ts";

/** Leaves only the names that the code below it uses. */
function trim(line: string, body: string) {
  const [, before = "", names, from = ""] = line.match(/^import([^{]*)\{([\s\S]*?)\}([\s\S]*)$/) ?? [];
  const uses = (name: string) => new RegExp(`\\b${name.trim().split(/\s+/).at(-1)}\\b`).test(body);
  if (names === undefined) return uses(line.match(/^import (?:\* as )?(\w+)/)?.[1] ?? "") ? line : "";
  const kept = names.split(",").map((n) => n.trim()).filter((n) => n && uses(n));
  if (kept.length === 0) return "";
  const short = `import${before}{ ${kept.join(", ")} }${from}`;
  return short.length <= 90 ? short : `import${before}{\n  ${kept.join(",\n  ")},\n}${from}`;
}

/** `button.tsx?examples` gives every example in the file with its comment, its source and that source as HTML. */
export function examples(): Plugin {
  return {
    name: "trueline:examples",
    enforce: "pre",
    async load(id) {
      const [file, query] = id.split("?");
      if (query !== "examples" || !file) return;
      this.addWatchFile(file);
      const text = await readFile(file, "utf8");
      const shiki = await highlighter;
      const imports = text.match(/^import[\s\S]*?;$/gm) ?? [];
      const found = [...text.matchAll(/(?:^\/\*\*([\s\S]*?)\*\/\n)?^export (default )?function (\w+)[\s\S]*?^}$/gm)].map((m) => {
        const body = m[0].replace(/^\/\*\*[\s\S]*?\*\/\n/, "");
        const used = imports.map((line) => trim(line, body)).filter(Boolean);
        const source = used.length ? `${used.join("\n")}\n\n${body}` : body;
        return {
          name: m[2] ? "default" : m[3]!,
          description: (m[1] ?? "").replace(/^\s*\* ?/gm, "").replace(/\s+/g, " ").trim(),
          source,
          html: shiki.codeToHtml(source, { lang: "tsx", theme: "trueline" }),
        };
      });
      found.sort((a, b) => Number(b.name === "default") - Number(a.name === "default"));
      return `export default ${JSON.stringify(found)};`;
    },
  };
}
