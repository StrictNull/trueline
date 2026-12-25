import { createFileRoute } from "@tanstack/react-router";
import { COMPONENT_NAV } from "@/components/docs/component-nav";
import { DocsShell } from "@/components/docs/layout";
import { CATEGORIES, CONTRACTS } from "@/lib/contracts";
import { EXAMPLES } from "@/lib/examples";
import { title } from "@/lib/names";
import { cn } from "@/lib/trueline";

const DESCRIPTION = "Every component comes with its contract and examples. They are copied into your project, and yours to change.";

export const Route = createFileRoute("/components/")({
  head: () => ({ meta: [{ title: "Components | Trueline" }, { name: "description", content: DESCRIPTION }] }),
  component: Components,
});

function Components() {
  return (
    <DocsShell nav={COMPONENT_NAV}>
      <div className="py-12">
        <h1 className="text-title-lg">Components</h1>
        <p className="mt-3 max-w-reading text-pretty text-body-lg text-muted-foreground">{DESCRIPTION}</p>
        {CATEGORIES.map(([category, name]) => {
          const list = CONTRACTS.filter((c) => c.category === category);
          if (list.length === 0) return null;
          return (
            <section key={category} className="mt-14 border-t-thick border-foreground pt-4">
              <h2 className="text-title-md">{name}</h2>
              <ul className="mt-6 grid gap-x-gutter gap-y-10 sm:grid-cols-2 xl:grid-cols-3">
                {list.map((contract) => (
                  <Specimen key={contract.name} name={contract.name} summary={contract.summary} />
                ))}
              </ul>
            </section>
          );
        })}
      </div>
    </DocsShell>
  );
}

/** Large components are drawn smaller, so that all of what matters is in the picture, and the smallest ones larger. */
const SCALE: Record<string, number> = {
  ...{ sidebar: 0.5, table: 0.6, card: 0.7, "empty-state": 0.75, accordion: 0.85 },
  ...{ avatar: 1.5, badge: 1.5, kbd: 1.5, spinner: 1.5 },
};
/** These are as wide as the place they are in. */
const WIDE = new Set(["progress", "separator", "sidebar", "table", "accordion"]);

function Specimen({ name, summary }: { name: string; summary: string }) {
  const Example = EXAMPLES[name]?.default;
  return (
    <li className="group relative min-w-0">
      {/* A picture of the component. The real one is on its own page. */}
      <div
        inert
        aria-hidden
        className="flex h-56 items-center-safe overflow-hidden rounded-card border border-thin border-border bg-background p-gutter transition-control group-hover:border-foreground"
      >
        <div
          className={cn("flex min-w-0 flex-1 justify-center *:min-w-0 *:max-w-full", WIDE.has(name) && "*:flex-1")}
          style={{ zoom: SCALE[name] }}
        >
          {Example && <Example />}
        </div>
      </div>
      <h3 className="mt-3 text-heading-md">
        <a
          href={`/components/${name}`}
          className="outline-none after:absolute after:inset-0 after:rounded-card focus-visible:after:outline-focus focus-visible:after:outline-offset-2 focus-visible:after:outline-ring focus-visible:after:outline-solid"
        >
          {title(name)}
        </a>
      </h3>
      <p className="mt-1 text-pretty text-body-sm text-muted-foreground">{summary.split(". ")[0]!.replace(/\.$/, "")}.</p>
    </li>
  );
}
