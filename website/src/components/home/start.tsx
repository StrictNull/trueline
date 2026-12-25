import { CopyCommand } from "@/components/site/copy-command";

const STEPS = [
  {
    title: "Set it up",
    command: "npx @strictnull/trueline init",
    text: "Writes your tokens, a stylesheet and a guide for agents, and says how to install Trueline in the project. If you already have a shadcn theme, every colour stays exactly as it is.",
  },
  {
    title: "Add what you need",
    command: "npx trueline add button field dialog",
    text: "Copies components into your project together with their contracts. They are your files from then on.",
  },
  {
    title: "Ask your agent for a page",
    command: "Build a settings page for event organisers",
    text: "The guide tells it which tokens and components exist, and to run the check before it says it is done.",
  },
  {
    title: "Keep it true",
    command: "npx trueline check",
    text: "Run it in your editor, before a commit or in CI. What was wrong before you started is a warning. What is new has to be fixed.",
  },
];

export function Start() {
  return (
    <section className="py-section">
      <div className="mx-auto flex max-w-wide flex-col gap-16 px-gutter">
        <h2 className="max-w-[16ch] text-balance text-display-md">Start with one command</h2>
        <ol className="grid border-t-thick border-foreground lg:grid-cols-4 lg:gap-x-8 lg:border-t-0">
          {STEPS.map(({ title, command, text }, i) => (
            <li
              key={title}
              className="flex flex-col items-start gap-stack-md border-b-thin border-border py-stack-lg lg:row-span-3 lg:grid lg:grid-rows-subgrid lg:justify-items-start lg:border-t-thick lg:border-b-0 lg:border-foreground lg:pt-stack-md"
            >
              <h3 className="flex gap-inline-sm text-heading-md">
                <span className="tabular-nums">{i + 1}.</span>
                {title}
              </h3>
              <p className="text-pretty text-body-md text-muted-foreground">{text}</p>
              <CopyCommand
                command={command}
                className="h-auto max-w-full items-start border-input py-3 text-start text-foreground hover:bg-accent [&_svg]:h-lh"
              />
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
