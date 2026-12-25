declare module "*.mdx" {
  import type { MDXProps } from "mdx/types";
  import type { ReactElement } from "react";
  export const frontmatter: { title: string; description: string };
  export const headings: { depth: 2 | 3; text: string; id: string }[];
  export default function Page(props: MDXProps): ReactElement;
}
declare module "*?code" {
  /** The file as it is. */
  export const source: string;
  /** The same with colours, as HTML. */
  const html: string;
  export default html;
}
