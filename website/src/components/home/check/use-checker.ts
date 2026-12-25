import { type RefObject, useEffect, useState } from "react";
import type { Finding } from "./findings";

type Check = (file: string, source: string) => Promise<Finding[]>;
type Result = { source: string; findings: Finding[]; ms: number; error?: string };

/** Loads the checker when the section comes near, and runs it on every change. */
export function useChecker(section: RefObject<HTMLElement | null>, file: string, source: string) {
  const [check, setCheck] = useState<{ run: Check }>();
  const [failed, setFailed] = useState(false);
  const [result, setResult] = useState<Result>({ source: "", findings: [], ms: 0 });

  useEffect(() => {
    const near = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        near.disconnect();
        import("./checker")
          .then(({ load }) => load())
          .then((run) => setCheck({ run }), () => setFailed(true));
      },
      { rootMargin: "800px" },
    );
    near.observe(section.current!);
    return () => near.disconnect();
  }, [section]);

  useEffect(() => {
    if (!check) return;
    let current = true;
    const start = performance.now();
    check.run(file, source).then(
      (findings) => current && setResult({ source, findings, ms: performance.now() - start }),
      // Half-typed code does not parse. The old marks would be in the wrong place, so only the reason is shown.
      (error: Error) => current && setResult({ source, findings: [], ms: 0, error: error.message }),
    );
    return () => {
      current = false;
    };
  }, [check, file, source]);

  return { result, ready: check !== undefined, failed };
}
