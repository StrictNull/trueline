// Shows examples side by side: /?component=button&theme=dark&density=compact&dir=rtl&contrast=more
import { DirectionProvider } from "@base-ui/react/direction-provider";
import { type ComponentType, StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";

type Module = Record<string, ComponentType<Record<string, unknown>>>;
const modules = import.meta.glob<Module>("../examples/*.tsx", { eager: true });
const query = new URLSearchParams(location.search);
const root = document.documentElement;
root.classList.toggle("dark", query.get("theme") === "dark");
root.dir = query.get("dir") ?? "ltr";
for (const mode of ["density", "contrast"]) {
  const value = query.get(mode);
  if (value) root.dataset[mode] = value;
}
const only = query.get("component")?.split(",");
/** `?props={"variant":"danger"}` goes to the default example. */
const props = JSON.parse(query.get("props") ?? "{}");

function Lab() {
  return (
    <main className="mx-auto flex max-w-content flex-col gap-stack-lg p-gutter">
      {Object.entries(modules)
        .map(([file, module]) => [file.split("/").pop()!.replace(".tsx", ""), module] as const)
        .filter(([name]) => !only || only.includes(name))
        .map(([name, module]) => (
          <section key={name} data-component={name} className="flex flex-col gap-stack-md">
            <h2 className="text-heading-md">{name}</h2>
            {Object.entries(module)
              .filter(([, value]) => typeof value === "function")
              .sort(([a], [b]) => Number(b === "default") - Number(a === "default"))
              .map(([example, Example]) => (
                <div key={example} data-example={example} className="flex flex-col gap-stack-sm">
                  <h3 className="text-caption-md text-muted-foreground">{example}</h3>
                  <div>{example === "default" ? <Example {...props} /> : <Example />}</div>
                </div>
              ))}
          </section>
        ))}
    </main>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <DirectionProvider direction={root.dir === "rtl" ? "rtl" : "ltr"}>
      <Lab />
    </DirectionProvider>
  </StrictMode>,
);
