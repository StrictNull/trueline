import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/agents")(doc(() => import("@/content/docs/agents.mdx")));
