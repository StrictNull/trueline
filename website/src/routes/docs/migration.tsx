import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/migration")(doc(() => import("@/content/docs/migration.mdx")));
