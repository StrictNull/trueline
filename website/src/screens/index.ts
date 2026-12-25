import type { ComponentType } from "react";
import Article from "./article";
import Assistant from "./assistant";
import Dashboard from "./dashboard";
import Overview from "./overview";
import Phone from "./phone";
import Settings from "./settings";
import Website from "./website";

/** Whole pages, each with its own landmarks. Change them in adapters/react-tailwind/blocks and run build/screens.sh. */
export const SCREENS: { name: string; title: string; Screen: ComponentType; phone?: boolean }[] = [
  { name: "overview", title: "Overview", Screen: Overview },
  { name: "dashboard", title: "Dashboard", Screen: Dashboard },
  { name: "settings", title: "Settings", Screen: Settings },
  { name: "website", title: "Website", Screen: Website },
  { name: "phone", title: "Phone", Screen: Phone, phone: true },
  { name: "assistant", title: "Assistant", Screen: Assistant },
  { name: "article", title: "Article", Screen: Article },
];
