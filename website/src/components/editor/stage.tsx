"use client";

import { Monitor, Smartphone, Tablet } from "lucide-react";
import { type CSSProperties, type RefObject, useEffect, useRef, useState } from "react";
import { type Live, PreviewFrame } from "@/components/preview/frame";
import { ModeSwitches } from "@/components/preview/modes";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import type { FromFrame, PreviewState, ToFrame } from "@/lib/preview";
import { cn } from "@/lib/trueline";
import { SCREENS } from "@/screens";
import { press } from "./keys";
import { Line } from "./line";
import { BEFORE, NOW, type View, look, useEditor } from "./store";

/** Width of the screen, and the lowest and highest it may get to fill the stage. */
const DEVICES = {
  phone: { icon: Smartphone, label: "Phone", width: 390, low: 700, high: 844 },
  tablet: { icon: Tablet, label: "Tablet", width: 820, low: 900, high: 1180 },
  desktop: { icon: Monitor, label: "Desktop", width: 1280, low: 720, high: 4000 },
} as const;

/** The controls above and below the screen. On a phone they scroll sideways, and elsewhere they may take a second line. */
const ROW = "flex min-h-12 shrink-0 items-center justify-between gap-x-2 gap-y-1 border-border bg-background px-2 py-1 max-md:overflow-x-auto md:flex-wrap";

type Size = { width: number; height: number };
const isSmall = (size?: Size) => !!size && size.width < 560;

function useSize(ref: RefObject<HTMLElement | null>) {
  const [size, setSize] = useState<Size>();
  useEffect(() => {
    const watch = new ResizeObserver(([entry]) => setSize({ width: entry!.contentRect.width, height: entry!.contentRect.height }));
    watch.observe(ref.current!);
    return () => watch.disconnect();
  }, [ref]);
  return size;
}

export function Stage() {
  const { screen, width, modes, vision, split } = useEditor((s) => s.view);
  const area = useRef<HTMLDivElement>(null);
  const right = useRef<HTMLIFrameElement>(null);
  const left = useRef<HTMLIFrameElement>(null);
  const below = useRef<HTMLDivElement>(null);
  const size = useSize(area);
  const [ready, setReady] = useState(false);
  useEffect(() => setReady(false), [split === "off"]);
  useEffect(() => {
    if (isSmall(size)) look({ width: "phone" });
  }, [size === undefined]);
  useFrames(left, right);

  const other: PreviewState = split === "theme" ? { ...modes, theme: modes.theme === "dark" ? "light" : "dark" } : modes;
  const shared = { size, width, screen, vision };
  return (
    <section aria-label="Preview" className="editor-stage flex min-h-0 min-w-0 flex-col">
      <Screens screen={screen} width={width} small={isSmall(size)} />
      <div className="relative">
        {/* The screens are full of controls, and with a line there are two of them. */}
        <button
          type="button"
          onClick={() => below.current?.querySelector("button")?.focus()}
          className="pointer-events-none absolute start-2 top-2 z-sticky rounded-control bg-foreground px-inset-md py-2 text-label-md whitespace-nowrap text-background opacity-0 outline-none focus-visible:opacity-100 focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid"
        >
          Skip the screen
        </button>
      </div>
      <div ref={area} className={cn("relative isolate min-h-0 flex-1 overflow-hidden", split !== "off" && ready && "hero")}>
        <Side {...shared} frame={right} modes={modes} live={NOW} label={split === "theme" ? modes.theme : split === "before" ? "after" : undefined} />
        {split !== "off" && (
          <Side
            {...shared}
            frame={left}
            modes={other}
            live={split === "before" ? BEFORE : NOW}
            label={split === "theme" ? other.theme : "before"}
            onShown={() => setReady(true)}
            className={ready ? "hero-true" : "invisible"}
          />
        )}
        {split !== "off" && ready && <Line root={area} says={split === "theme" ? "Light and dark meet here" : "Before and after meet here"} />}
      </div>
      <div ref={below} className={cn(ROW, "border-t-thin")}>
        <ToggleGroup
          variant="segmented"
          size="sm"
          aria-label="What the line shows"
          className="max-w-none shrink-0"
          value={[split]}
          onValueChange={([next]) => next && look({ split: next as View["split"] })}
        >
          <ToggleGroupItem value="off">One view</ToggleGroupItem>
          <ToggleGroupItem value="theme">Light and dark</ToggleGroupItem>
          <ToggleGroupItem value="before">Before and after</ToggleGroupItem>
        </ToggleGroup>
        <ModeSwitches state={modes} onChange={(next) => look({ modes: next })} className="gap-0 max-md:max-w-none max-md:shrink-0 max-md:flex-nowrap" />
      </div>
    </section>
  );
}

function Screens({ screen, width, small }: Pick<View, "screen" | "width"> & { small: boolean }) {
  const show = (name: string) => {
    const [from, to] = [screen, name].map((n) => SCREENS.find((s) => s.name === n));
    look({ screen: name, width: to?.phone || small ? "phone" : from?.phone ? "desktop" : width });
  };
  return (
    <div className={cn(ROW, "border-b-thin")}>
      <ToggleGroup size="sm" aria-label="Screen" className="max-md:max-w-none max-md:shrink-0 max-md:flex-nowrap" value={[screen]} onValueChange={([next]) => next && show(next)}>
        {SCREENS.map(({ name, title }) => (
          <ToggleGroupItem key={name} value={name}>
            {title}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      <ToggleGroup
        variant="segmented"
        size="sm"
        aria-label="Width of the screen"
        className="max-w-none shrink-0"
        value={[width]}
        onValueChange={([next]) => next && look({ width: next as View["width"] })}
      >
        {Object.entries(DEVICES).map(([name, { icon: Icon, label }]) => (
          <ToggleGroupItem key={name} value={name} aria-label={label}>
            <Icon aria-hidden />
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </div>
  );
}

/** Both sides scroll together, and keys that no control in a frame wants still reach the editor. */
function useFrames(left: RefObject<HTMLIFrameElement | null>, right: RefObject<HTMLIFrameElement | null>) {
  useEffect(() => {
    const hear = ({ data, source, origin }: MessageEvent<FromFrame>) => {
      const windows = [left.current?.contentWindow, right.current?.contentWindow];
      if (origin !== location.origin || !windows.includes(source as Window)) return;
      if (data.type === "trueline:key") press(data);
      if (data.type === "trueline:scroll") {
        const to = windows.find((w) => w !== source);
        to?.postMessage({ type: "trueline:scroll", top: data.top } satisfies ToFrame, location.origin);
      }
    };
    addEventListener("message", hear);
    return () => removeEventListener("message", hear);
  }, [left, right]);
}

const LABELS = { light: "Light", dark: "Dark", before: "Before the last change", after: "Now" };

type SideProps = Pick<View, "screen" | "width" | "vision"> & {
  size?: Size;
  frame: RefObject<HTMLIFrameElement | null>;
  modes: PreviewState;
  live: Live;
  label?: keyof typeof LABELS;
  onShown?: () => void;
  className?: string;
};

/** One half of the stage. Its ground is light under a light design and dark under a dark one. */
function Side({ size, width, screen, vision, frame, modes, live, label, onShown, className }: SideProps) {
  const [shown, setShown] = useState(false);
  const start = label === "before" || className !== undefined;
  const box = size && place(size, DEVICES[width]);
  return (
    <div
      className={cn(
        "absolute inset-0 overflow-hidden",
        modes.theme === "dark" ? "bg-inverse text-inverse-foreground dark:bg-background dark:text-muted-foreground" : "bg-muted text-muted-foreground dark:bg-inverse dark:text-inverse-foreground",
        className,
      )}
    >
      {box && (
        <div className="editor-screen absolute" style={{ ...box, "--vision": vision === "full" ? "none" : `url(#${vision})` } as CSSProperties}>
          {label && <p className={cn("absolute bottom-full py-2 text-label-sm", start ? "start-0" : "end-0")}>{LABELS[label]}</p>}
          <PreviewFrame
            ref={frame}
            show={`screens/${screen}`}
            title={`The screen in your design${label ? `, ${LABELS[label].toLowerCase()}` : ""}`}
            state={modes}
            live={live}
            fit="fill"
            className={cn("transition-overlay", !shown && "opacity-0")}
            onShown={() => {
              setShown(true);
              onShown?.();
            }}
          />
        </div>
      )}
    </div>
  );
}

/** The screen keeps its real width and is made smaller as a whole, like a print of it. */
function place(size: Size, device: (typeof DEVICES)[keyof typeof DEVICES]) {
  const edge = isSmall(size) ? 12 : 24;
  const [room, rise] = [size.width - 2 * edge, size.height - 34 - edge];
  // Where there is little height, such as on a phone, it stays readable and the rest is a scroll away.
  const scale = Math.min(1, room / device.width, isSmall(size) ? 1 : Math.max(rise / device.low, 0.45));
  const width = device.width === 1280 ? Math.max(device.width, Math.floor(room / scale)) : device.width;
  const height = Math.min(device.high, rise / scale);
  return { width, height, top: 34, left: (size.width - width * scale) / 2, transform: `scale(${scale})`, "--scale": scale } as CSSProperties;
}
