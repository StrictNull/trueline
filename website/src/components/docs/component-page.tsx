"use client";

import { Check, X } from "lucide-react";
import type { ReactNode } from "react";
import { CopyCommand } from "@/components/site/copy-command";
import { CONTRACTS, type Contract } from "@/lib/contracts";
import { camel, title } from "@/lib/names";
import { type ExampleSource } from "@/lib/example-sources";
import { EXAMPLES } from "@/lib/examples";
import { CodeBlock } from "./code-block";
import { COMPONENT_NAV } from "./component-nav";
import { DocsShell } from "./layout";
import { useMDXComponents } from "./mdx";
import { Playground } from "./playground";

const { h2: H2, h3: H3, p: P, table: Table, th: Th, td: Td, code: Code } = useMDXComponents() as Record<string, (props: object) => ReactNode> as Record<
  "h2" | "h3" | "p" | "table" | "th" | "td" | "code",
  (props: { id?: string; className?: string; children?: ReactNode }) => ReactNode
>;

/** Examples and contracts write names in backticks. */
const prose = (text = "") => text.split("`").map((part, i) => (i % 2 ? <Code key={i}>{part}</Code> : part));

const words = (name: string) => title(name.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase());

export function ComponentPage({ name, examples }: { name: string; examples: ExampleSource[] }) {
  const contract = CONTRACTS.find((c) => c.name === name)!;
  const [first, ...more] = examples;
  const prompt = `Use the ${name} from @/components/ui/${name}. Read design/contracts/${name}.yaml and design/examples/${name}.tsx first, and run "npx trueline check --changed" before you say it is done.`;
  return (
    <DocsShell nav={COMPONENT_NAV}>
      <article className="min-w-0 max-w-240 py-12">
        <h1 className="text-balance text-title-lg">{title(name)}</h1>
        <p className="mt-3 max-w-reading text-pretty text-body-lg text-muted-foreground">{prose(contract.summary)}</p>
        <div className="mt-8">
          <Playground key={name} contract={contract} />
        </div>
        <div className="mt-6 flex flex-wrap gap-inline-md">
          <CopyCommand command={`npx trueline add ${name}`} className="h-auto min-h-control-lg max-w-full border-input py-2 text-start wrap-anywhere" />
        </div>

        {first && (
          <>
            <H2 id="use-it">Use it</H2>
            {first.description && <P>{prose(first.description)}</P>}
            <CodeBlock html={first.html} />
          </>
        )}
        {more.length > 0 && <H2 id="examples">Examples</H2>}
        {more.map((example) => {
          const Example = EXAMPLES[name]?.[example.name];
          return (
            <section key={example.name}>
              <H3 id={example.name}>{words(example.name)}</H3>
              <P>{prose(example.description)}</P>
              <div className="mt-4 overflow-hidden rounded-card border border-thin border-border">
                <div className="flex justify-center p-gutter *:min-w-0 *:max-w-full">{Example && <Example />}</div>
              </div>
              <CodeBlock html={example.html} className="mt-3" />
            </section>
          );
        })}

        <ContractTables contract={contract} />

        <H2 id="ask-your-agent">Ask your agent</H2>
        <P>Paste this before what you want it to build.</P>
        <CopyCommand command={prompt} className="mt-4 h-auto max-w-full items-start border-input py-3 text-start wrap-anywhere" />
      </article>
    </DocsShell>
  );
}

function ContractTables({ contract }: { contract: Contract }) {
  const { accessibility: a11y, guidance } = contract;
  const props = Object.entries(contract.props ?? {});
  return (
    <>
      {guidance && (
        <>
          <H2 id="guidance">Guidance</H2>
          <div className="mt-4 grid gap-gutter md:grid-cols-2">
            <Advice title="Do" icon={<Check aria-hidden className="mt-1 size-icon-md shrink-0 text-success-subtle-foreground" />} list={guidance.do} />
            <Advice title="Avoid" icon={<X aria-hidden className="mt-1 size-icon-md shrink-0 text-danger-subtle-foreground" />} list={guidance.avoid} />
          </div>
        </>
      )}

      <H2 id="contract">The contract</H2>
      <P>
        From <Code>design/contracts/{contract.name}.yaml</Code>. The check compares the component with it.
      </P>
      {props.length > 0 && (
        <>
          <H3 id="options">Options</H3>
          <Table>
            <thead>
              <tr>
                <Th>Name</Th>
                <Th>Values</Th>
                <Th>Default</Th>
                <Th>Meaning</Th>
              </tr>
            </thead>
            <tbody>
              {props.map(([name, prop]) => (
                <tr key={name}>
                  <Td>
                    <Code>{camel(name)}</Code>
                  </Td>
                  <Td>{prop.values?.join(", ") ?? { boolean: "On or off", text: "Text", number: "Number" }[prop.type ?? "text"]}</Td>
                  <Td>{prop.required ? "Required" : prop.default === undefined ? "None" : prop.type === "boolean" ? (prop.default ? "On" : "Off") : String(prop.default)}</Td>
                  <Td>{prose(prop.description)}</Td>
                </tr>
              ))}
            </tbody>
          </Table>
        </>
      )}

      <H3 id="parts">Parts and tokens</H3>
      <Table>
        <thead>
          <tr>
            <Th>Part</Th>
            <Th>Property</Th>
            <Th>Token</Th>
          </tr>
        </thead>
        <tbody>
          {Object.entries(contract.tokens).flatMap(([part, uses]) =>
            Object.entries(uses).flatMap(([property, use]) =>
              (typeof use === "string" ? [["", use]] : Object.entries(use)).map(([state, token]) => (
                <tr key={part + property + state}>
                  <Td>{title(part)}</Td>
                  <Td>
                    {title(property)}
                    {state && <span className="text-muted-foreground"> when {state}</span>}
                  </Td>
                  <Td>
                    <Code>{token}</Code>
                  </Td>
                </tr>
              )),
            ),
          )}
        </tbody>
      </Table>

      <H3 id="accessibility">Accessibility</H3>
      <P>
        Screen readers meet it as {a11y.role === "none" ? "plain content" : <Code>{a11y.role}</Code>}
        . {prose(a11y.name?.note)}
      </P>
      {a11y.keys && (
        <Table>
          <thead>
            <tr>
              <Th>Key</Th>
              <Th>What it does</Th>
            </tr>
          </thead>
          <tbody>
            {Object.entries(a11y.keys).map(([key, action]) => (
              <tr key={key}>
                <Td>
                  <Code>{key}</Code>
                </Td>
                <Td>{title(action)}</Td>
              </tr>
            ))}
          </tbody>
        </Table>
      )}
    </>
  );
}

function Advice({ title: heading, icon, list = [] }: { title: string; icon: ReactNode; list?: string[] }) {
  if (list.length === 0) return null;
  return (
    <div>
      <p className="text-heading-sm">{heading}</p>
      <ul className="mt-2 flex flex-col gap-2">
        {list.map((line) => (
          <li key={line} className="flex gap-inline-sm text-body-md">
            {icon}
            <span>{prose(line)}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
