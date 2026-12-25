import { Link } from "@tanstack/react-router";
import { Logo } from "@/components/site/logo";
import { ThemeToggle } from "@/components/site/theme";
import { Take } from "./take";

const focus = "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid";
const link = `inline-flex min-h-target-min items-center rounded-sm text-label-md transition-control hover:text-link aria-[current=page]:text-link ${focus}`;

/** The header of the site, as wide as the window and with the one thing to do at the end. */
export function Bar() {
  return (
    <header className="editor-bar flex h-14 items-center gap-2 sm:gap-gutter border-b-thin border-border bg-background px-gutter">
      <Link to="/" className={`me-auto rounded-sm ${focus}`}>
        <Logo />
      </Link>
      <nav aria-label="Main" className="flex items-center gap-8 max-md:hidden">
        <a href="/docs" className={link}>
          Docs
        </a>
        <a href="/components" className={link}>
          Components
        </a>
        <a href="/editor" aria-current="page" className={link}>
          Editor
        </a>
      </nav>
      <ThemeToggle className={`grid size-control-md cursor-pointer place-items-center rounded-control transition-control hover:bg-accent ${focus}`} />
      <Take />
    </header>
  );
}
