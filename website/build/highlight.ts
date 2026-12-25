import { readFile } from "node:fs/promises";
import { createCssVariablesTheme, createHighlighter } from "shiki";
import type { Plugin } from "vite";

/** Colours come from the site's own tokens, in styles/code.css. */
export const theme = createCssVariablesTheme({ name: "trueline", variablePrefix: "--code-" });
const languages = ["tsx", "ts", "css", "yaml", "json", "bash", "swift", "kotlin", "dart", "java", "properties", "diff"];
export const highlighter = createHighlighter({ themes: [theme], langs: languages });

/** `import html from "./button.tsx?code"` gives highlighted HTML, so the browser needs no highlighter. */
export function code(): Plugin {
  return {
    name: "trueline:code",
    enforce: "pre",
    async load(id) {
      const [file, query] = id.split("?");
      if (query !== "code" || !file) return;
      this.addWatchFile(file);
      const source = (await readFile(file, "utf8")).trimEnd();
      const lang = file.split(".").pop()!;
      const html = (await highlighter).codeToHtml(source, { lang: languages.includes(lang) ? lang : "text", theme: "trueline" });
      return `export const source = ${JSON.stringify(source)};\nexport default ${JSON.stringify(html)};`;
    },
  };
}
