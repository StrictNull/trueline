import { byName } from "./names";

/** An example as text: its comment, its code, and the code with colours as HTML. */
export type ExampleSource = { name: string; description: string; source: string; html: string };

const sources = byName(import.meta.glob<ExampleSource[]>("/design/examples/*.tsx", { query: "?examples", import: "default" }));
export const exampleSources = (component: string) => sources[component]?.() ?? Promise.resolve([]);
