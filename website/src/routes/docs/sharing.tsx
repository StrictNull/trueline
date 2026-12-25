import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/sharing")(doc(() => import("@/content/docs/sharing.mdx")));
