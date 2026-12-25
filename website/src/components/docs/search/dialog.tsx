"use client";

import { useRouter } from "@tanstack/react-router";
import { Box, FileText, Hash, SlidersHorizontal } from "lucide-react";
import { useEffect, useState } from "react";
import { Command } from "@/components/ui/command";
import { title } from "@/lib/names";
import { type Entry, find } from "./find";

const ICONS = { page: FileText, section: Hash, component: Box, editor: SlidersHorizontal };
type Group = { label: string; entries: Entry[]; most: number };

async function load(): Promise<Group[]> {
  const { pages, components } = (await import("virtual:trueline-search")).default;
  return [
    {
      label: "Pages",
      most: 20,
      entries: [
        ...pages.map(({ path, title, description }): Entry => ({ path, title, kind: "page", text: description })),
        { path: "/components", kind: "page", title: "All components", text: "Every component with its contract and examples" },
        { path: "/editor", kind: "editor", title: "Open the editor", text: "Change colour, type and shape on real screens, and share the design" },
      ],
    },
    {
      label: "Sections",
      most: 12,
      entries: pages.flatMap((page) =>
        page.sections.map(({ id, title, text }): Entry => ({ path: page.path, hash: id, kind: "section", title, page: page.title, text })),
      ),
    },
    {
      label: "Components",
      most: 40,
      entries: components.map((c): Entry => ({ path: `/components/${c.name}`, kind: "component", title: title(c.name), text: c.summary })),
    },
  ];
}

export type SearchDialogProps = { label: string; open: boolean; onOpenChange: (open: boolean) => void };

/** Everything behind the search button. It loads with the index, the first time someone searches. */
export default function SearchDialog({ label, open, onOpenChange }: SearchDialogProps) {
  const router = useRouter();
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState<Group[]>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    setQuery("");
    if (!open || index) return;
    setFailed(false);
    load().then(setIndex, () => setFailed(true));
  }, [open]);
  const groups = (index ?? [])
    .filter((group) => query || group.label !== "Sections")
    .map((group) => ({ label: group.label, ...find(group.entries, query, group.most) }))
    .filter((group) => group.best > 0)
    .sort((a, b) => b.best - a.best)
    .map(({ label, entries }) => ({
      label,
      items: entries.map(({ path, hash, kind, title, page }) => {
        const Icon = ICONS[kind];
        return {
          id: `${path}#${hash ?? ""}`,
          label: title,
          detail: page,
          icon: <Icon aria-hidden />,
          // Chosen and sorted here already, so the command itself should keep every one.
          keywords: [query],
          onSelect: () => void router.navigate({ to: path, hash }),
        };
      }),
    }));
  return (
    // The command keeps what is typed to itself, but the event comes through here.
    <div className="contents" onInput={(event) => setQuery((event.target as HTMLInputElement).value)}>
      <Command
        label={label}
        groups={groups}
        emptyText={index ? undefined : failed ? "The search could not load. Close it and try again." : "Loading"}
        shortcut={null}
        open={open}
        onOpenChange={onOpenChange}
      />
    </div>
  );
}
