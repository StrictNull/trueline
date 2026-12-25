import { DirectionProvider } from "@base-ui/react/direction-provider";
import { createFileRoute } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { EXAMPLES } from "@/lib/examples";
import { loadFont } from "@/lib/fonts";
import { DEFAULT_PREVIEW, type FromFrame, type PreviewState, type ToFrame, apply } from "@/lib/preview";
import { SCREENS } from "@/screens";

/** The page inside every preview frame. It shows one example or screen, and takes its state from the page around it. */
export const Route = createFileRoute("/preview")({
  component: Preview,
  head: () => ({ meta: [{ title: "Preview | Trueline" }, { name: "robots", content: "noindex" }] }),
});

type Page = Pick<PreviewState, "dir" | "props"> & { show: string };
const same = (a: Page | undefined, b: Page) => a?.show === b.show && a.dir === b.dir && JSON.stringify(a.props) === JSON.stringify(b.props);
const tell = (message: FromFrame) => parent !== window && parent.postMessage(message, location.origin);

function Preview() {
  const box = useRef<HTMLDivElement>(null);
  const [page, setPage] = useState<Page>();

  useEffect(() => {
    const query = new URLSearchParams(location.search);
    const first = query.get("show") ?? "button";
    const theme = query.get("theme") === "dark" ? "dark" : "light";

    const take = (show: string, state: PreviewState) => {
      apply(state);
      state.fonts?.forEach(loadFont);
      // Most messages only bring new colours or sizes, and then React has nothing to do.
      const next = { show, dir: state.dir, props: state.props };
      setPage((old) => (same(old, next) ? old : next));
    };
    // Alone, or before the page around it has spoken, it shows the site's own design.
    if (parent === window) take(first, { ...DEFAULT_PREVIEW, theme });
    else apply({ ...DEFAULT_PREVIEW, theme });

    // Where the page was told to scroll, so it does not report that back.
    let told: number | undefined;
    const hear = ({ origin, data }: MessageEvent<ToFrame>) => {
      if (origin !== location.origin) return;
      if (data.type === "trueline:state") take(data.show, data.state);
      if (data.type === "trueline:scroll") {
        scrollTo({ top: data.top, behavior: "instant" });
        told = scrollY;
      }
    };
    const scroll = () => {
      if (told === undefined || Math.abs(scrollY - told) > 1) tell({ type: "trueline:scroll", top: scrollY });
      told = undefined;
    };
    const key = (event: KeyboardEvent) => {
      if (event.target !== document.body || event.defaultPrevented) return;
      const { key, ctrlKey, metaKey, shiftKey } = event;
      if (key === " ") event.preventDefault();
      tell({ type: "trueline:key", key, ctrlKey, metaKey, shiftKey });
    };
    // Links and forms belong to a product that does not exist, so they lead nowhere.
    const stay = (event: Event) => {
      if (event.type === "submit" || (event.target as Element).closest("a[href]")) event.preventDefault();
    };
    addEventListener("click", stay);
    addEventListener("submit", stay);
    addEventListener("message", hear);
    addEventListener("scroll", scroll, { passive: true });
    addEventListener("keydown", key);
    tell({ type: "trueline:ready" });
    const watch = new ResizeObserver(() => tell({ type: "trueline:height", height: Math.ceil(box.current!.getBoundingClientRect().height) }));
    watch.observe(box.current!);
    return () => {
      removeEventListener("click", stay);
      removeEventListener("submit", stay);
      removeEventListener("message", hear);
      removeEventListener("scroll", scroll);
      removeEventListener("keydown", key);
      watch.disconnect();
    };
  }, []);
  useEffect(() => {
    if (!page) return;
    scrollTo({ top: 0, behavior: "instant" });
    tell({ type: "trueline:shown" });
  }, [page?.show]);

  return (
    // Menus and sliders ask the provider which way to go, not the page.
    <DirectionProvider direction={page?.dir ?? "ltr"}>
      <div ref={box}>{page && <Shown {...page} />}</div>
      <FocusRing />
    </DirectionProvider>
  );
}

/**
 * A frame never matches `:focus` on the page around it. So when the keyboard arrives at the frame itself, and not
 * at something in it, the ring is drawn here.
 */
function FocusRing() {
  const [scale, setScale] = useState(0);
  useEffect(() => {
    let pressed = false;
    const look = () => {
      const on = document.hasFocus() && !pressed && document.activeElement === document.body;
      const frame = window.frameElement as HTMLIFrameElement | null;
      // The editor makes its frames smaller, and the ring should stay as thick as the others.
      setScale(on && frame ? frame.getBoundingClientRect().width / frame.offsetWidth || 1 : 0);
    };
    const point = () => {
      pressed = true;
      look();
    };
    const key = () => {
      pressed = false;
      look();
    };
    const leave = () => {
      // Another place on the page, and not another window.
      if (parent.document.hasFocus()) pressed = false;
      setScale(0);
    };
    // What had focus is still the active element while the next one gets it.
    const later = () => setTimeout(look);
    addEventListener("pointerdown", point, true);
    addEventListener("keydown", key, true);
    addEventListener("focus", look);
    addEventListener("blur", leave);
    document.addEventListener("focusin", look);
    document.addEventListener("focusout", later);
    return () => {
      removeEventListener("pointerdown", point, true);
      removeEventListener("keydown", key, true);
      removeEventListener("focus", look);
      removeEventListener("blur", leave);
      document.removeEventListener("focusin", look);
      document.removeEventListener("focusout", later);
    };
  }, []);
  if (!scale) return null;
  // Rounded up, or a part of a pixel would make the ring thin and pale.
  const width = `round(up, calc(var(--outline-width-focus) / ${scale}), 1px)`;
  return (
    <div
      aria-hidden
      className="pointer-events-none fixed z-tooltip outline-ring outline-solid"
      style={{ inset: width, outlineWidth: width }}
    />
  );
}

function Shown({ show, props }: Page) {
  if (show.startsWith("screens/")) {
    const Screen = SCREENS.find((s) => `screens/${s.name}` === show)?.Screen;
    if (Screen) return <Screen />; // It has a <main> and padding of its own.
  }
  const Example = EXAMPLES[show]?.default;
  return (
    <main className="flex min-h-40 items-center justify-center bg-background p-gutter text-foreground">
      {Example ? <Example {...props} /> : <p className="text-body-md">There is nothing to show under the name {show}.</p>}
    </main>
  );
}
