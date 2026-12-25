import { readFile, readdir } from "node:fs/promises";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { createProcessor } from "@mdx-js/mdx";
import type { Nodes, Parents, Root, RootContent } from "mdast";
import remarkFrontmatter from "remark-frontmatter";
import remarkGfm from "remark-gfm";
import type { Plugin } from "vite";
import { parse } from "yaml";
import { DOCS_NAV } from "../src/components/docs/nav.ts";
import { SITE } from "../src/lib/site.ts";

const at = (path: string) => fileURLToPath(new URL(`../${path}`, import.meta.url));
const processor = createProcessor({ remarkPlugins: [remarkGfm, remarkFrontmatter] });

export type Page = { path: string; title: string; description: string; tree: Root; markdown: string };
export type Component = { name: string; summary: string; category: string };

const isTag = (node: Nodes) => node.type === "mdxJsxFlowElement" || node.type === "mdxJsxTextElement";
const isCode = (node: Nodes) => ["mdxjsEsm", "mdxFlowExpression", "mdxTextExpression", "yaml"].includes(node.type);

/** The markdown as it was written, without imports, expressions and tags. The text inside a tag stays. */
function plain(source: string, nodes: RootContent[]): string {
  return nodes
    .map((node) => {
      if (isCode(node)) return "";
      if (node.type === "mdxJsxFlowElement") return plain(source, node.children as RootContent[]);
      const { start } = node.position!;
      return inline(source, node).replaceAll(`\n${" ".repeat(start.column - 1)}`, "\n");
    })
    .filter(Boolean)
    .join("\n\n");
}

function inline(source: string, node: Nodes): string {
  if (isCode(node)) return "";
  let from = node.position!.start.offset!;
  let text = "";
  const children = (node as Parents).children ?? [];
  for (const child of children) {
    if (!isTag(node)) text += source.slice(from, child.position!.start.offset);
    text += inline(source, child);
    from = child.position!.end.offset!;
  }
  return isTag(node) ? text : text + source.slice(from, node.position!.end.offset);
}

/** Every page of the documentation, in reading order. */
export function readPages(): Promise<Page[]> {
  const paths = DOCS_NAV.flatMap((group) => group.pages.map(([path]) => path));
  return Promise.all(
    paths.map(async (path) => {
      const source = await readFile(at(`src/content/docs/${path === "/docs" ? "index" : basename(path)}.mdx`), "utf8");
      const tree = processor.parse(source) as Root;
      const front = tree.children.find((node) => node.type === "yaml");
      const { title, description } = parse(front?.value ?? "") as { title: string; description: string };
      return { path, title, description, tree, markdown: `# ${title}\n\n${description}\n\n${plain(source, tree.children)}\n` };
    }),
  );
}

export async function readComponents(): Promise<Component[]> {
  const names = (await readdir(at("design/contracts"))).filter((name) => name.endsWith(".yaml")).sort();
  return Promise.all(names.map(async (name) => parse(await readFile(at(`design/contracts/${name}`), "utf8")) as Component));
}

const ABOUT =
  "A design system that agents build with and people adjust. Tokens, components and written contracts live in the project, and a checker finds what drifts.";

async function write(): Promise<Record<string, string>> {
  const [pages, components] = await Promise.all([readPages(), readComponents()]);
  const page = new Map(pages.map((p) => [p.path, p]));
  const groups = DOCS_NAV.map(({ title, pages }) => {
    const lines = pages.map(([path]) => `- [${page.get(path)!.title}](${path}.md): ${page.get(path)!.description}`);
    return `## ${title}\n\n${lines.join("\n")}`;
  });
  const list = components.map((c) => `- [${c.name}](/components/${c.name}): ${c.summary}`);
  const addresses = ["/", ...page.keys(), "/components", ...components.map((c) => `/components/${c.name}`), "/editor"];
  return {
    ...Object.fromEntries(pages.map((p) => [`${p.path}.md`, p.markdown])),
    "/llms.txt": `# Trueline\n\n> ${ABOUT}\n\nAll pages in one file: [llms-full.txt](/llms-full.txt)\n\n${groups.join("\n\n")}\n\n## Components\n\n${list.join("\n")}\n`,
    "/llms-full.txt": pages.map((p) => p.markdown.replace("\n", `\n\nAddress: ${p.path}\n`)).join("\n---\n\n"),
    "/sitemap.xml": `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${addresses.map((path) => `  <url><loc>${SITE}${path}</loc></url>`).join("\n")}\n</urlset>\n`,
    "/robots.txt": `User-agent: *\nDisallow: /preview\n\nSitemap: ${SITE}/sitemap.xml\n`,
  };
}

const TYPES: Record<string, string> = { md: "text/markdown", txt: "text/plain", xml: "application/xml" };

/** The documentation as text for agents, and the files that search engines ask for. */
export function agentsFiles(): Plugin {
  return {
    name: "trueline:agents-files",
    configureServer(server) {
      server.middlewares.use(async (request, response, next) => {
        const path = request.url?.split("?")[0] ?? "";
        const type = TYPES[path.split(".")[1] ?? ""];
        if (!type) return next();
        try {
          const text = (await write())[path];
          if (text === undefined) return next();
          response.setHeader("content-type", `${type}; charset=utf-8`).end(text);
        } catch (error) {
          next(error);
        }
      });
    },
    async generateBundle() {
      if (this.environment.name !== "client") return;
      for (const [path, source] of Object.entries(await write())) this.emitFile({ type: "asset", fileName: path.slice(1), source });
    },
  };
}
