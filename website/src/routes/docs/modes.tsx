import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/modes")(doc(() => import("@/content/docs/modes.mdx")));
