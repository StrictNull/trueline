export type NavGroup = { title: string; pages: readonly (readonly [path: string, title: string])[] };

/** Every page of the documentation, in reading order. */
export const DOCS_NAV: NavGroup[] = [
  {
    title: "Start",
    pages: [
      ["/docs", "Get started"],
      ["/docs/existing-app", "Add it to an app you have"],
      ["/docs/agents", "Work with agents"],
    ],
  },
  {
    title: "The system",
    pages: [
      ["/docs/tokens", "Tokens"],
      ["/docs/modes", "Themes and other modes"],
      ["/docs/contracts", "Contracts"],
      ["/docs/components", "Building components"],
      ["/docs/accessibility", "Accessibility"],
    ],
  },
  {
    title: "Keeping it true",
    pages: [
      ["/docs/check", "The check"],
      ["/docs/rules", "Every rule"],
      ["/docs/design-rules", "Why these design rules"],
      ["/docs/migration", "Fixing old code"],
      ["/docs/proof", "Does it help?"],
    ],
  },
  {
    title: "Beyond one app",
    pages: [
      ["/docs/sharing", "Share a design"],
      ["/docs/export", "Other platforms"],
      ["/docs/editor", "The editor"],
      ["/docs/commands", "Every command"],
    ],
  },
];

export const PAGES = DOCS_NAV.flatMap((group) => group.pages.map(([path, title]) => ({ path, title, group: group.title })));
