import { createFileRoute } from "@tanstack/react-router";
import { doc } from "@/components/docs/doc";

export const Route = createFileRoute("/docs/contracts")(doc(() => import("@/content/docs/contracts.mdx")));
