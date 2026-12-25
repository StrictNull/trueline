import { fileURLToPath } from "node:url";
import mdx from "@mdx-js/rollup";
import rehypeShiki from "@shikijs/rehype";
import tailwindcss from "@tailwindcss/vite";
import { tanstackStart } from "@tanstack/react-start/plugin/vite";
import react from "@vitejs/plugin-react";
import rehypeSlug from "rehype-slug";
import remarkFrontmatter from "remark-frontmatter";
import remarkGfm from "remark-gfm";
import remarkMdxFrontmatter from "remark-mdx-frontmatter";
import { defineConfig } from "vite";
import { agentsFiles } from "./build/agents-files.ts";
import { examples } from "./build/examples.ts";
import { headings } from "./build/headings.ts";
import { code, theme } from "./build/highlight.ts";
import { search } from "./build/search.ts";
import { yaml } from "./build/yaml.ts";

const path = (to: string) => fileURLToPath(new URL(to, import.meta.url));

export default defineConfig({
  // The pages are written by asking this server. On Linux "localhost" can be another address than the one it listens on.
  preview: { host: "127.0.0.1" },
  // An alias and not `tsconfigPaths`, which leaves MDX files out.
  resolve: { alias: { "@/design": path("./design"), "@": path("./src") } },
  plugins: [
    code(),
    yaml(),
    examples(),
    search(),
    agentsFiles(),
    {
      enforce: "pre",
      ...mdx({
        remarkPlugins: [remarkGfm, remarkFrontmatter, remarkMdxFrontmatter, headings],
        rehypePlugins: [rehypeSlug, [rehypeShiki, { theme }]],
        providerImportSource: "@/components/docs/mdx",
      }),
    },
    tailwindcss(),
    // Every page becomes a file, so the site can be hosted anywhere.
    tanstackStart({ prerender: { enabled: true, crawlLinks: true, autoSubfolderIndex: true } }),
    // Has to come after tanstackStart().
    react({ include: /\.(mdx|tsx?)$/ }),
  ],
});
