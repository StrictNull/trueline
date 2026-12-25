import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/export")(doc(() => import("@/content/docs/export.mdx")));
