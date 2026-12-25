import { Fragment, type RefObject, useEffect, useRef } from "react";
import { slip } from "./drift";

export const LINES = ["Hold every", "screen to the", "same line."];

/** Tells every letter how far along the screen it is, so it can straighten up as the line comes near. */
function usePlaces(ref: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const measure = () => {
      const letters = [...element.querySelectorAll<HTMLElement>("[data-letter]")];
      const places = letters.map((l) => (l.getBoundingClientRect().left + l.offsetWidth / 2) / innerWidth);
      letters.forEach((l, i) => l.style.setProperty("--at", places[i]!.toFixed(3)));
    };
    const watch = new ResizeObserver(measure);
    watch.observe(element);
    document.fonts.ready.then(measure);
    return () => watch.disconnect();
  }, [ref]);
}

export function DriftedHeadline() {
  const ref = useRef<HTMLParagraphElement>(null);
  usePlaces(ref);
  let count = 0;
  return (
    <p ref={ref} className="font-heading text-display-lg">
      {LINES.map((line) => (
        <span key={line} className="block">
          {line.split(" ").map((word, i) => (
            <Fragment key={word}>
              {i > 0 && " "}
              <span className="whitespace-nowrap">
                {[...word].map((letter, j) => (
                  <span key={j} data-letter className="relative inline-block" style={slip(count++)}>
                    <span className="invisible">{letter}</span>
                    <span className="hero-letter">{letter}</span>
                  </span>
                ))}
              </span>
            </Fragment>
          ))}
        </span>
      ))}
    </p>
  );
}

export function Headline() {
  return (
    <h1 className="font-heading text-display-lg">
      {LINES.map((line) => (
        <span key={line} className="block">
          {line}{" "}
        </span>
      ))}
    </h1>
  );
}
