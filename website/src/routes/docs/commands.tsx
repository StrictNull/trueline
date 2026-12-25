import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/commands")(doc(() => import("@/content/docs/commands.mdx")));
