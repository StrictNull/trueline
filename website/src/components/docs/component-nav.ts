import { CATEGORIES, CONTRACTS } from "@/lib/contracts";
import { title } from "@/lib/names";
import type { NavGroup } from "./nav";

export const COMPONENT_NAV: NavGroup[] = [
  { title: "Components", pages: [["/components", "All components"]] },
  ...CATEGORIES.map(([category, name]) => ({
    title: name,
    pages: CONTRACTS.filter((c) => c.category === category).map((c) => [`/components/${c.name}`, title(c.name)] as const),
  })).filter((group) => group.pages.length > 0),
];
