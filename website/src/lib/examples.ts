import type { ComponentType } from "react";
import { byName } from "./names";

export type Example = ComponentType<Record<string, unknown>>;
type Module = Record<string, Example>;

/** The examples of each component. `default` takes the options from the contract. */
export const EXAMPLES = byName(import.meta.glob<Module>("/design/examples/*.tsx", { eager: true }));
