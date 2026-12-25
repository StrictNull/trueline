"use client";

import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { type Look, looks, prepare, useLook, wear } from "@/lib/look";
import { cn } from "@/lib/trueline";
import css from "@/styles/looks.css?url";
import { SCENES } from "./scenes";
import "./sweep.css";

/** Six presets side by side, like strips of material. Any of them can be put on the whole page. */
export function Looks() {
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => {
    const near = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        near.disconnect();
        looks.forEach(prepare);
      },
      { rootMargin: "600px" },
    );
    near.observe(list.current!);
    return () => near.disconnect();
  }, []);

  return (
    <section className="pt-section">
      <link rel="stylesheet" href={css} precedence="looks" />
      <div className="mx-auto grid max-w-wide gap-x-16 gap-y-stack-lg px-gutter lg:grid-cols-[1.35fr_1fr]">
        <h2 className="max-w-[15ch] text-balance text-display-md">Change your mind in one line</h2>
        <p className="max-w-reading self-end text-pretty text-body-lg text-muted-foreground">
          Colour, type, corners, lines, shadows and motion come from a handful of choices, kept in one short code. Here are six. Put one on
          this page and watch every component follow.
        </p>
      </div>
      <ul
        ref={list}
        data-trueline-allow="font-count: Each of these shows another design in its own font."
        className="mt-16 grid sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-6"
      >
        {looks.map((look) => (
          <Strip key={look.name} look={look} />
        ))}
      </ul>
    </section>
  );
}

function Strip({ look }: { look: Look }) {
  const worn = useLook()?.name === look.name;
  const [busy, setBusy] = useState(false);
  return (
    <li
      data-look={look.name}
      className={cn(
        // The colours are what each strip shows, so Windows high contrast mode leaves the whole strip alone.
        "flex min-w-0 flex-col bg-background forced-color-adjust-none px-6 pt-10 pb-8 font-sans text-body-md text-foreground xl:min-h-152",
        look.name === "console" && "dark",
      )}
    >
      <h3 className="text-title-lg">{look.title}</h3>
      <p className="mt-3 text-body-sm text-muted-foreground">{look.description}</p>
      <div className="my-auto py-10">{SCENES[look.name]}</div>
      <Button
        className="self-start"
        loading={busy}
        onClick={async () => {
          setBusy(true);
          await wear(worn ? undefined : look);
          setBusy(false);
        }}
      >
        {worn ? "Put it back" : `Try ${look.title}`}
      </Button>
    </li>
  );
}
