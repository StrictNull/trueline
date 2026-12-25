"use client";

import { Check, Copy } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { Files } from "./files";
import { useEditor } from "./store";

/** The end of every visit: the design as a command, a message, a link or files. */
export function Take() {
  const design = useEditor((s) => s.design);
  return (
    <Dialog>
      <DialogTrigger render={<Button disabled={!design} focusableWhenDisabled />}>Use this design</DialogTrigger>
      <DialogContent width="content" className="editor-take gap-0 overflow-y-auto py-0">
        {design && (
          <>
            <Ways code={design.code} />
            <Files recipe={design.recipe} />
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}

function Ways({ code }: { code: string }) {
  const command = `npx @strictnull/trueline init --recipe ${code}`;
  const message = `Set up Trueline in this project with the design I made. Run "${command}", then read the instructions it adds. Build with the components and tokens in design/, and run "npx trueline check --changed" before you say it is done.`;
  const link = `${location.origin}/editor?r=${code}`;
  return (
    <div className="flex flex-col gap-stack-lg bg-primary p-8 text-primary-foreground">
      <DialogTitle className="text-title-lg">Use this design</DialogTitle>
      <Way title="Run it in your project" copy="Copy the command" text={command}>
        <code className="block text-code-md break-all">{command}</code>
      </Way>
      <Way title="Or let your agent do it" copy="Copy the message" text={message}>
        <p className="text-body-sm wrap-anywhere">{message}</p>
      </Way>
      <Way title="Or send it to someone" copy="Copy the link" text={link}>
        <p className="text-body-sm">The link opens the editor with this design, for them to look at or change.</p>
      </Way>
    </div>
  );
}

function Way({ title, copy, text, children }: { title: string; copy: string; text: string; children: ReactNode }) {
  const [state, setState] = useState<"copied" | "refused">();
  useEffect(() => {
    if (!state) return;
    const timer = setTimeout(() => setState(undefined), 2500);
    return () => clearTimeout(timer);
  }, [state]);
  const Icon = state === "copied" ? Check : Copy;
  return (
    <section className="flex flex-col items-start gap-3 border-t-thin border-current pt-stack-md">
      <h3 className="text-heading-md">{title}</h3>
      {children}
      <Button
        size="sm"
        className="border-primary-foreground bg-primary-foreground text-primary hover:bg-primary-foreground/90 focus-visible:outline-primary-foreground active:bg-primary-foreground/80"
        onClick={() => navigator.clipboard.writeText(text).then(() => setState("copied"), () => setState("refused"))}
      >
        <Icon aria-hidden />
        <span aria-live="polite">{state === "copied" ? "Copied" : state === "refused" ? "Select the text and copy it" : copy}</span>
      </Button>
    </section>
  );
}
