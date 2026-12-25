import { Mark } from "./logo";

const link =
  "inline-flex min-h-target-min items-center rounded-sm underline-offset-4 outline-none hover:underline focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-primary-foreground focus-visible:outline-solid";

const LINKS = [
  ["Get started", "/docs"],
  ["Tokens", "/docs/tokens"],
  ["Contracts", "/docs/contracts"],
  ["Checking", "/docs/check"],
  ["Components", "/components"],
  ["Editor", "/editor"],
] as const;

/** Ends the page the way it began: one blue field and one straight line. */
export function Footer() {
  return (
    <footer className="overflow-hidden bg-primary text-primary-foreground">
      <div className="mx-auto max-w-wide px-gutter pt-section">
        <nav aria-label="Footer" className="flex flex-wrap gap-x-8 gap-y-stack-md text-label-lg">
          {LINKS.map(([label, href]) => (
            <a key={href} href={href} className={link}>
              {label}
            </a>
          ))}
        </nav>
        <p
          aria-hidden
          className="footer-name mt-section flex items-end font-heading font-bold"
          // The name and the weight are 5.1 letters wide together, and fill the page from edge to edge at any width.
          style={{ fontSize: "min((100vw - 2 * var(--spacing-gutter)) / 5.1, 18.6rem)" }}
        >
          <span>Trueline</span>
          <Mark className="footer-mark shrink-0" />
        </p>
      </div>
    </footer>
  );
}
