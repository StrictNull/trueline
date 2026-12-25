import { Link } from "@tanstack/react-router";
import { Search } from "@/components/docs/search/search";
import { Logo } from "./logo";
import { ThemeToggle } from "./theme";

const focus =
  "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid";
const link = `inline-flex min-h-target-min items-center rounded-sm text-label-md transition-control hover:text-link aria-[current=page]:text-link ${focus}`;

export function Header() {
  return (
    // The scroll padding of the page keeps headings that are jumped to, and what gets focus, out from under this bar.
    <header className="sticky top-0 z-sticky border-b-thin border-border bg-background [html:has(&)]:scroll-pt-16">
      <a
        href="#content"
        className={`absolute start-gutter top-2 -translate-y-20 rounded-control bg-foreground px-inset-md py-2 text-label-md text-background focus:translate-y-0 ${focus}`}
      >
        Skip to content
      </a>
      <div className="mx-auto flex h-14 max-w-wide items-center gap-4 px-gutter sm:gap-8">
        <Link to="/" className={`me-auto rounded-sm ${focus}`}>
          <Logo />
        </Link>
        <nav aria-label="Main" className="flex items-center gap-4 sm:gap-8">
          <a href="/docs" className={link}>
            Docs
          </a>
          <a href="/components" className={`max-sm:hidden ${link}`}>
            Components
          </a>
          <a href="/editor" className={link}>
            Editor
          </a>
        </nav>
        <Search />
        <ThemeToggle
          className={`-me-2 grid size-control-md cursor-pointer place-items-center rounded-control transition-control hover:bg-accent ${focus}`}
        />
      </div>
    </header>
  );
}
