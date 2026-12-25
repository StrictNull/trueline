import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/design-rules")(doc(() => import("@/content/docs/design-rules.mdx")));
