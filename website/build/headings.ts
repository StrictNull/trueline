import Slugger from "github-slugger";
import { valueToEstree } from "estree-util-value-to-estree";
import type { Heading, Root } from "mdast";
import { toString } from "mdast-util-to-string";

/** Adds `export const headings` to every page, for the list beside it. */
export function headings() {
  return (tree: Root) => {
    const slugger = new Slugger();
    const list = tree.children
      .filter((n): n is Heading => n.type === "heading")
      .map((n) => ({ depth: n.depth, text: toString(n), id: slugger.slug(toString(n)) }))
      .filter((h) => h.depth === 2 || h.depth === 3);
    tree.children.unshift({
      type: "mdxjsEsm",
      value: "",
      data: {
        estree: {
          type: "Program",
          sourceType: "module",
          body: [
            {
              type: "ExportNamedDeclaration",
              specifiers: [],
              attributes: [],
              source: null,
              declaration: {
                type: "VariableDeclaration",
                kind: "const",
                declarations: [
                  { type: "VariableDeclarator", id: { type: "Identifier", name: "headings" }, init: valueToEstree(list) },
                ],
              },
            },
          ],
        },
      },
    } as never);
  };
}
