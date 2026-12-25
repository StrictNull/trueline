import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/proof")(doc(() => import("@/content/docs/proof.mdx")));
