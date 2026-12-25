"use client";

import { type RefObject, useEffect, useRef, useState } from "react";
import type { FromFrame, PreviewState, ToFrame } from "@/lib/preview";
import { cn } from "@/lib/trueline";

/** State that changes many times a second, such as a design while someone moves a slider. React never sees it. */
export type Live = {
  /** Nothing as long as there is nothing to show yet. */
  get: () => Partial<PreviewState> | undefined;
  subscribe: (changed: () => void) => () => void;
};

type Props = {
  /** What to show: `button`, or a screen such as `screens/dashboard`. */
  show: string;
  title: string;
  state: PreviewState;
  live?: Live;
  /** Grows with its content, or fills the space it is given. */
  fit?: "content" | "fill";
  minHeight?: number;
  /** Called when the frame shows its first state. */
  onShown?: () => void;
  ref?: RefObject<HTMLIFrameElement | null>;
  className?: string;
};

/** A page of its own, so modes, overlays and screen width behave as they would in an app. */
export function PreviewFrame({ show, title, state, live, fit = "content", minHeight = 0, onShown, ref, className }: Props) {
  const own = useRef<HTMLIFrameElement>(null);
  const frame = ref ?? own;
  const [height, setHeight] = useState(minHeight || 160);
  // Only the first state is in the address. A new address would load the page again.
  const [src] = useState(`/preview?show=${encodeURIComponent(show)}&theme=${state.theme}`);

  const send = useRef(() => {});
  useEffect(() => {
    send.current = () => {
      const now = live ? live.get() : {};
      if (!now) return;
      frame.current?.contentWindow?.postMessage({ type: "trueline:state", show, state: { ...state, ...now } } satisfies ToFrame, location.origin);
    };
    send.current();
  }, [frame, show, state, live]);
  useEffect(() => live?.subscribe(() => send.current()), [live]);

  const shown = useRef(onShown);
  shown.current = onShown;
  useEffect(() => {
    const hear = (event: MessageEvent<FromFrame>) => {
      if (event.source !== frame.current?.contentWindow || event.origin !== location.origin) return;
      if (event.data.type === "trueline:ready") send.current();
      if (event.data.type === "trueline:shown") shown.current?.();
      if (event.data.type === "trueline:height") setHeight(Math.max(minHeight, event.data.height));
    };
    addEventListener("message", hear);
    // Served with the page, the frame may have been ready before this script was.
    send.current();
    return () => removeEventListener("message", hear);
  }, [frame, minHeight]);

  return (
    <iframe
      ref={frame}
      title={title}
      src={src}
      className={cn("block w-full bg-background", fit === "fill" && "h-full", className)}
      style={fit === "content" ? { height } : undefined}
    />
  );
}
