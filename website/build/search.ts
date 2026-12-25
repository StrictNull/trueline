import Slugger from "github-slugger";
import type { Nodes } from "mdast";
import { toString } from "mdast-util-to-string";
import type { Plugin } from "vite";
import { type Page, readComponents, readPages } from "./agents-files.ts";

const ID = "virtual:trueline-search";

function sections({ tree }: Page) {
  const slugger = new Slugger();
  const found: { id: string; title: string; text: string }[] = [];
  for (const node of tree.children) {
    if (node.type === "heading") found.push({ id: slugger.slug(toString(node)), title: toString(node), text: "" });
    else if (node.type !== "code" && found.length) found.at(-1)!.text += `${words(node)} `;
  }
  return found;
}

/** `toString` puts the cells of a table together without a space. */
const words = (node: Nodes): string =>
  "children" in node && node.type !== "paragraph" ? node.children.map(words).join(" ") : toString(node);

async function index() {
  const [pages, components] = await Promise.all([readPages(), readComponents()]);
  return {
    pages: pages.map((page) => ({ path: page.path, title: page.title, description: page.description, sections: sections(page) })),
    components: components.map(({ name, summary }) => ({ name, summary })),
  };
}

export type SearchIndex = Awaited<ReturnType<typeof index>>;

/** `import("virtual:trueline-search")` gives what the search can find. */
export function search(): Plugin {
  return {
    name: "trueline:search",
    resolveId: (id) => (id === ID ? `\0${ID}` : undefined),
    async load(id) {
      if (id === `\0${ID}`) return `export default ${JSON.stringify(await index())};`;
    },
    hotUpdate({ file }) {
      const module = file.endsWith(".mdx") && this.environment.moduleGraph.getModuleById(`\0${ID}`);
      if (module) this.environment.moduleGraph.invalidateModule(module);
    },
  };
}
