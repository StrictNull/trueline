import { lazyRouteComponent } from "@tanstack/react-router";
import type { ComponentType } from "react";
import { DocsPage } from "./layout";
import { CopyMarkdown } from "./search/copy-markdown";

type Page = {
  default: ComponentType;
  frontmatter: { title: string; description: string };
  headings: { depth: 2 | 3; text: string; id: string }[];
};

/** What a route needs to show an MDX file, which only loads with its own page: `doc(() => import("@/content/docs/tokens.mdx"))`. */
export function doc(load: () => Promise<Page>) {
  return {
    loader: async () => (await load()).frontmatter,
    head: ({ loaderData }: { loaderData?: Page["frontmatter"] }) => ({
      meta: [{ title: `${loaderData?.title} | Trueline` }, { name: "description", content: loaderData?.description }],
    }),
    component: lazyRouteComponent(async () => {
      const { default: Content, frontmatter, headings } = await load();
      return {
        default: () => (
          <DocsPage title={frontmatter.title} description={frontmatter.description} headings={headings}>
            <CopyMarkdown />
            <div>
              <Content />
            </div>
          </DocsPage>
        ),
      };
    }),
  };
}
