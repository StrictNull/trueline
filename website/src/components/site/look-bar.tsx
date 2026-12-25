"use client";

import { lazy, Suspense } from "react";
import { useLook } from "@/lib/look";

const Bar = lazy(() => import("./look-bar-content"));

/** Stays at the bottom while the website wears another look, so the way back is never far. */
export function LookBar() {
  const look = useLook();
  return (
    <div className="pointer-events-none fixed inset-x-0 bottom-0 z-toast flex p-gutter">
      <div role="status">
        <Suspense>{look && <Bar look={look} />}</Suspense>
      </div>
    </div>
  );
}
