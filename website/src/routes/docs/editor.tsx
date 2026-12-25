import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/editor")(doc(() => import("@/content/docs/editor.mdx")));
