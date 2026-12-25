import { HeadContent, Outlet, Scripts, createRootRoute } from "@tanstack/react-router";
import { LookBar } from "@/components/site/look-bar";
import { SocialTags } from "@/components/site/social-tags";
import { THEME_SCRIPT } from "@/components/site/theme";
import archivo from "@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2?url";
import css from "../styles/app.css?url";

const TITLE = "Trueline: a design system your agents can't drift from";
const DESCRIPTION =
  "Tokens, components and written contracts that live in your repo, and a fast checker that catches what drifts. Built for people who build with AI agents.";

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: "utf-8" },
      { name: "viewport", content: "width=device-width, initial-scale=1" },
      { title: TITLE },
      { name: "description", content: DESCRIPTION },
    ],
    links: [
      { rel: "stylesheet", href: css },
      // The headline and the text use it, and nothing should move when it arrives.
      { rel: "preload", as: "font", type: "font/woff2", href: archivo, crossOrigin: "anonymous" },
      { rel: "icon", type: "image/svg+xml", href: "/favicon.svg" },
    ],
    scripts: [{ children: THEME_SCRIPT }],
  }),
  component: () => (
    <html lang="en" suppressHydrationWarning>
      <head>
        <HeadContent />
        <SocialTags />
      </head>
      <body>
        <Outlet />
        <LookBar />
        <Scripts />
      </body>
    </html>
  ),
});
