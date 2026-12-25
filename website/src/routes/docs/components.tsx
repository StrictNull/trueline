import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/components")(doc(() => import("@/content/docs/components.mdx")));
