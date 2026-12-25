import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/check")(doc(() => import("@/content/docs/check.mdx")));
