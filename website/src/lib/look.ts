import { useSyncExternalStore } from "react";
import { flushSync } from "react-dom";
import looks from "@/data/looks.json";
import { loadFont } from "./fonts";

export type Look = (typeof looks)[number];
export { looks };

let worn: Look | undefined;
let wasDark = false;
const listeners = new Set<() => void>();

/** The look this website wears right now. Nothing until a visitor picks one. */
export const useLook = () =>
  useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => worn,
    () => undefined,
  );

/** Fetches the letters first, so they do not jump when the look changes. Gives up after a moment on a slow line. */
export function prepare(look: Look) {
  const ready = look.fonts.map(async (name) => {
    await loadFont(name);
    await Promise.all([400, 700].map((weight) => document.fonts.load(`${weight} 16px "${name}"`)));
  });
  return Promise.race([Promise.all(ready), new Promise((done) => setTimeout(done, 1500))]);
}

/** Puts a look on the whole website, or takes it off. A line sweeps across, and leaves the new look behind it. */
export async function wear(look: Look | undefined) {
  if (look) await prepare(look);
  const root = document.documentElement;
  const change = () => {
    if (!worn) wasDark = root.classList.contains("dark");
    root.classList.toggle("dark", look?.name === "console" || wasDark);
    if (look) root.dataset.look = look.name;
    else delete root.dataset.look;
    worn = look;
    flushSync(() => listeners.forEach((tell) => tell()));
  };
  if (!document.startViewTransition || matchMedia("(prefers-reduced-motion: reduce)").matches) return change();

  const line = document.createElement("div");
  line.className = "look-line";
  document.body.append(line);
  root.dataset.turning = "";
  const turn = document.startViewTransition(change);
  await turn.finished.finally(() => {
    line.remove();
    delete root.dataset.turning;
  });
}
