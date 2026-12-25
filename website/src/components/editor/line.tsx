"use client";

import { type RefObject, useEffect, useRef } from "react";
import { Bob } from "@/components/home/hero/bob";
import "@/components/home/hero/hero.css";
import { usePlumbLine } from "@/components/home/hero/plumb-line";
import { useEditor } from "./store";

const STEPS: Record<string, number> = { ArrowLeft: -0.02, ArrowDown: -0.02, ArrowRight: 0.02, ArrowUp: 0.02, PageDown: -0.1, PageUp: 0.1 };

/** The plumb line from the landing page, hung in front of the preview. */
export function Line({ root, says }: { root: RefObject<HTMLElement | null>; says: string }) {
  const bob = useRef<HTMLButtonElement>(null);
  const line = usePlumbLine(root, bob);

  useEffect(() => {
    const hung = root.current!;
    return () => {
      // The next line that is hung here falls into place again.
      delete hung.dataset.ready;
      for (const name of ["--true-side", "--string", "--line"]) hung.style.removeProperty(name);
    };
  }, [root]);

  // Shuffling shakes the table a little.
  const shuffles = useEditor((s) => s.shuffles);
  const seen = useRef(shuffles);
  useEffect(() => {
    if (shuffles === seen.current) return;
    seen.current = shuffles;
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const { goal, move } = line.current;
    move(goal + (shuffles % 2 ? 0.02 : -0.02), "key");
    const back = setTimeout(() => line.current.move(goal, "key"), 90);
    return () => {
      clearTimeout(back);
      line.current.move(goal, "key");
    };
  }, [line, shuffles]);

  return (
    <>
      <div aria-hidden className="hero-string pointer-events-none absolute inset-0 bg-foreground" />
      <Bob
        ref={bob}
        className="max-md:h-20 max-md:w-10"
        aria-label={says}
        aria-valuenow={55}
        onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
        onPointerMove={(e) => {
          if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
          const box = root.current!.getBoundingClientRect();
          line.current.move((e.clientX - box.left) / box.width, "hand");
        }}
        onKeyDown={(e) => {
          const to = e.key === "Home" ? 0 : e.key === "End" ? 1 : line.current.goal + (STEPS[e.key] ?? NaN);
          if (Number.isNaN(to)) return;
          e.preventDefault();
          line.current.move(to, "key");
        }}
      />
    </>
  );
}
