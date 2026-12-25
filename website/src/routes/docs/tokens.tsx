import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/tokens")(doc(() => import("@/content/docs/tokens.mdx")));
