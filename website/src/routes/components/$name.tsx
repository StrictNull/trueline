import { createFileRoute, notFound } from "@tanstack/react-router";
import { ComponentPage } from "@/components/docs/component-page";
import { title } from "@/lib/names";
import { exampleSources } from "@/lib/example-sources";

export const Route = createFileRoute("/components/$name")({
  loader: async ({ params }) => {
    // Loaded here and not above, or every page would carry all contracts.
    const { CONTRACTS } = await import("@/lib/contracts");
    const contract = CONTRACTS.find((c) => c.name === params.name);
    if (!contract) throw notFound();
    return { summary: contract.summary, examples: await exampleSources(params.name) };
  },
  head: ({ params, loaderData }) => ({
    meta: [{ title: `${title(params.name)} | Trueline` }, { name: "description", content: loaderData?.summary }],
  }),
  component: function Component() {
    return <ComponentPage name={Route.useParams().name} examples={Route.useLoaderData().examples} />;
  },
});
