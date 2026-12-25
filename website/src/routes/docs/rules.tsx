import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/rules")(doc(() => import("@/content/docs/rules.mdx")));
