/** The shape of a file in design/contracts, as `trueline contracts --json` prints it too. */
export type Prop = { type?: "boolean" | "text" | "number"; values?: string[]; default?: string | boolean | number; required?: boolean; description?: string };
export type TokenUse = string | Record<string, string>;
export type Contract = {
  contract: 1;
  name: string;
  summary: string;
  category: "forms" | "actions" | "overlays" | "navigation" | "display" | "feedback";
  parts: Record<string, { required?: boolean; note?: string; "shown-when"?: string }>;
  props?: Record<string, Prop>;
  states: string[];
  tokens: Record<string, Record<string, TokenUse>>;
  accessibility: {
    role: string;
    name?: { required?: boolean; from?: string; note?: string };
    keys?: Record<string, string>;
    focus?: Record<string, unknown>;
    target?: Record<string, string>;
    contrast?: { part: string; on: string; min: number; states?: string[] }[];
    [more: string]: unknown;
  };
  guidance?: { do?: string[]; avoid?: string[] };
};

const files = import.meta.glob<{ default: Contract }>("/design/contracts/*.yaml", { eager: true });
export const CONTRACTS = Object.values(files)
  .map((file) => file.default)
  .sort((a, b) => a.name.localeCompare(b.name));

export const CATEGORIES = [
  ["actions", "Actions"],
  ["forms", "Forms"],
  ["navigation", "Navigation"],
  ["overlays", "Overlays"],
  ["feedback", "Feedback"],
  ["display", "Display"],
] as const;
