"use client";

import { useRef } from "react";
import { ByStrictNull } from "@/components/site/by-strictnull";
import { CopyCommand } from "@/components/site/copy-command";
import { ButtonLink } from "@/components/ui/button";
import { Bob } from "./bob";
import "./hero.css";
import { DriftedHeadline, Headline } from "./headline";
import { usePlumbLine } from "./plumb-line";
import { DriftedOrders, Orders } from "./orders";

const INTRO =
  "Trueline puts a design system in your app's code: colours, text styles and components, with rules for how to use them. Agents build from it, you adjust it, and a check finds what does not follow.";

/** Both versions lie in the same cell, so the text decides how high the hero is and nothing is cut off. */
const layer = "col-start-1 row-start-1 grid min-w-0 overflow-clip";
const frame = "relative mx-auto w-full min-w-0 max-w-wide px-gutter pt-[clamp(2.5rem,6vh,4.5rem)] min-[60rem]:pb-16";
/** On wide screens it stands in the space above the headline and moves nothing: the card beside the text hangs at a fixed height. */
const by = "flex w-fit mb-stack-md min-[60rem]:-mt-8 min-[60rem]:mb-2";
const text = "mt-[clamp(1.5rem,4vh,2.75rem)] flex max-w-md flex-col items-start gap-stack-lg";

export function Hero() {
  const root = useRef<HTMLElement>(null);
  const bob = useRef<HTMLButtonElement>(null);
  const line = usePlumbLine(root, bob);
  const place = (x: number) => {
    const box = root.current!.getBoundingClientRect();
    return (x - box.left) / box.width;
  };

  return (
    <section ref={root} className="hero relative isolate grid min-h-[max(42rem,min(100svh-3.5rem,60rem))] overflow-clip bg-muted">
      <div
        aria-hidden
        className={layer}
        data-trueline-allow="contrast-text: This side shows what drift looks like, and the true version of everything in it lies on top."
      >
        <div className={frame}>
          <ByStrictNull tabIndex={-1} className={by} />
          <DriftedHeadline />
          <div className={text}>
            <p className="text-body-lg">{INTRO}</p>
            {/* Real links, because the line may have been moved past them. Not in the tab order: the true ones are. */}
            <div className="flex min-h-control-lg flex-wrap items-center gap-inline-md">
              <a href="/editor" tabIndex={-1} className="drifted-cta">
                open Editor
              </a>
              <span className="drifted-command max-sm:hidden">npx @strictnull/trueline init</span>
            </div>
          </div>
          <DriftedOrders />
        </div>
      </div>

      <div
        className={`hero-true ${layer} bg-primary text-primary-foreground`}
        // Something focused behind the line would be invisible, so the line moves out of its way.
        onFocus={(e) => {
          const end = place(e.target.getBoundingClientRect().right) + 0.03;
          if (end > line.current.goal) line.current.move(end, "key");
        }}
      >
        <div className={frame}>
          <ByStrictNull className={by} />
          <Headline />
          <div className={text}>
            <p className="text-body-lg">{INTRO}</p>
            <div className="flex min-h-control-lg flex-wrap items-center gap-inline-md">
              <ButtonLink
                href="/editor"
                size="lg"
                className="border-primary-foreground bg-primary-foreground text-primary hover:bg-primary-foreground/90 focus-visible:outline-primary-foreground active:bg-primary-foreground/80"
              >
                Open the editor
              </ButtonLink>
              <CopyCommand command="npx @strictnull/trueline init" className="hover:bg-primary-hover max-sm:hidden" />
            </div>
          </div>
          <Orders />
        </div>
      </div>

      <div aria-hidden className="hero-string pointer-events-none absolute inset-0 bg-foreground" />
      <div aria-hidden className="hero-sides pointer-events-none absolute top-3 flex text-label-md whitespace-nowrap">
        <span className="text-primary-foreground">With Trueline</span>
        <span className="text-foreground">Without</span>
      </div>
      <Bob
        ref={bob}
        aria-valuenow={55}
        onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
        onPointerMove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && line.current.move(place(e.clientX), "hand")}
        onKeyDown={(e) => {
          const step = { ArrowLeft: -0.02, ArrowDown: -0.02, ArrowRight: 0.02, ArrowUp: 0.02, PageDown: -0.1, PageUp: 0.1 }[e.key];
          const to = e.key === "Home" ? 0 : e.key === "End" ? 1 : step && line.current.goal + step;
          if (to === undefined) return;
          e.preventDefault();
          line.current.move(to, "key");
        }}
      />
    </section>
  );
}
