import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/accessibility")(doc(() => import("@/content/docs/accessibility.mdx")));
