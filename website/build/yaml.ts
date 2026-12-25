import { readFile } from "node:fs/promises";
import type { Plugin } from "vite";
import { parse } from "yaml";

/** Lets the pages import contracts. */
export function yaml(): Plugin {
  return {
    name: "trueline:yaml",
    enforce: "pre",
    async load(id) {
      if (!id.endsWith(".yaml")) return;
      return `export default ${JSON.stringify(parse(await readFile(id, "utf8")))};`;
    },
  };
}
