import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/existing-app")(doc(() => import("@/content/docs/existing-app.mdx")));
