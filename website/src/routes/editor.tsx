import { createFileRoute } from "@tanstack/react-router";
import { Editor } from "@/components/editor/editor";

export const Route = createFileRoute("/editor")({
  component: Editor,
  head: () => ({
    meta: [
      { title: "Editor | Trueline" },
      { name: "description", content: "Adjust colour, type, shape and space, see them on real screens at once, and take the design with you." },
    ],
  }),
});
