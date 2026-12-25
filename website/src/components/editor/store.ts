import { useSyncExternalStore } from "react";
import type { Live } from "@/components/preview/frame";
import { type Design, type Preset, ask } from "@/lib/engine";
import { DEFAULT_PREVIEW, type PreviewState } from "@/lib/preview";
import { DEFAULT_RECIPE, type Group, type Recipe, fontsOf } from "./recipe";

export type View = {
  /** The name of a screen in website/src/screens. */
  screen: string;
  width: "phone" | "tablet" | "desktop";
  modes: PreviewState;
  vision: "full" | "protanopia" | "deuteranopia" | "tritanopia";
  /** What the plumb line shows on its left: nothing, the other theme, or the design before the last change. */
  split: "off" | "theme" | "before";
};

type State = {
  recipe: Recipe;
  /** The engine's answer. While someone drags, it can be a few milliseconds behind the recipe. */
  design?: Design;
  before?: Design;
  past: Recipe[];
  future: Recipe[];
  locks: Group[];
  /** How many times someone has shuffled. The line in the preview swings each time. */
  shuffles: number;
  presets: Preset[];
  view: View;
  problem?: { kind: "engine" | "code"; text: string };
};

const START: State = {
  recipe: DEFAULT_RECIPE,
  past: [],
  future: [],
  locks: [],
  shuffles: 0,
  presets: [],
  view: { screen: "overview", width: "desktop", modes: DEFAULT_PREVIEW, vision: "full", split: "theme" },
};

// Not in React, because a slider changes it many times a second and only few parts of the page care.
let state = START;
const listeners = new Set<() => void>();

function set(next: Partial<State>) {
  state = { ...state, ...next };
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** Renders again only when what `pick` returns has changed. */
export function useEditor<T>(pick: (state: State) => T): T {
  return useSyncExternalStore(
    subscribe,
    () => pick(state),
    () => pick(START),
  );
}
export const useRecipe = () => useEditor((s) => s.recipe);

/** For the preview frames, which take a new design without React. */
function live(pick: (state: State) => Design | undefined): Live {
  return {
    get: () => {
      const design = pick(state);
      return design && { css: design.css, fonts: fontsOf(design.recipe) };
    },
    subscribe: (changed) => {
      let last = pick(state);
      return subscribe(() => {
        const next = pick(state);
        if (next === last) return;
        last = next;
        changed();
      });
    },
  };
}
export const NOW = live((s) => s.design);
export const BEFORE = live((s) => s.before ?? s.design);

let building = false;

/** Builds the newest recipe. Changes that arrive in the meantime share the next turn. */
async function build() {
  if (building) return;
  building = true;
  try {
    let recipe: Recipe;
    do {
      recipe = state.recipe;
      set({ design: await ask("design", recipe) });
    } while (recipe !== state.recipe);
  } catch (error) {
    set({ problem: { kind: "engine", text: (error as Error).message } });
  } finally {
    building = false;
  }
  remember();
}

let writing: ReturnType<typeof setTimeout>;

/** Puts the design in the address. Browsers limit how often that may happen, so it waits for a pause. */
function remember() {
  clearTimeout(writing);
  writing = setTimeout(() => {
    if (!state.design) return;
    const url = new URL(location.href);
    url.searchParams.set("r", state.design.code);
    // Not `history.replaceState`, which the router replaces with one that renders the page again.
    History.prototype.replaceState.call(history, history.state, "", url);
  }, 200);
}

/** The design one step back, for the left side of the line. */
async function compare() {
  const recipe = state.past.at(-1);
  if (state.view.split !== "before" || !recipe) return set({ before: undefined });
  const before = await ask("design", recipe).catch(() => undefined);
  if (recipe === state.past.at(-1)) set({ before });
}

// Moving one slider is one step back, however often its value changed on the way.
let moving: string | undefined;
let rest: ReturnType<typeof setTimeout>;
let held = false;
if (typeof window !== "undefined") {
  addEventListener("pointerdown", () => (held = true), true);
  for (const end of ["pointerup", "pointercancel"]) addEventListener(end, () => (held = false), true);
}
function settle() {
  clearTimeout(rest);
  rest = setTimeout(() => (held ? settle() : (moving = undefined)), 900);
}

/** Changes the design. Give a control that moves a name, so its changes become one step. */
export function change(next: Partial<Recipe>, name?: string) {
  const step = !name || name !== moving;
  set({ recipe: { ...state.recipe, ...next }, future: [], ...(step && { past: [...state.past, state.recipe].slice(-200) }) });
  moving = name;
  settle();
  if (step) void compare();
  void build();
}

export function deal(next: Recipe) {
  change(next);
  set({ shuffles: state.shuffles + 1 });
}

function travel(from: "past" | "future", to: "past" | "future") {
  const recipe = state[from].at(-1);
  if (!recipe) return;
  moving = undefined;
  set({ recipe, [from]: state[from].slice(0, -1), [to]: [...state[to], state.recipe] });
  void compare();
  void build();
}
export const undo = () => travel("past", "future");
export const redo = () => travel("future", "past");

export function toggleLock(group: Group) {
  const { locks } = state;
  set({ locks: locks.includes(group) ? locks.filter((g) => g !== group) : [...locks, group] });
}

export function look(view: Partial<View>) {
  set({ view: { ...state.view, ...view } });
  if (view.split) void compare();
}

export const dismiss = () => set({ problem: undefined });

/** Starts the engine and opens the design in the address, if there is one. */
export async function open() {
  dismiss();
  try {
    set({ presets: await ask("presets") });
  } catch (error) {
    return set({ problem: { kind: "engine", text: (error as Error).message } });
  }
  const code = new URLSearchParams(location.search).get("r");
  if (code && code !== state.design?.code) {
    try {
      const design = await ask("design", code);
      // Someone who comes back with another link can still go back to what they had.
      if (state.design) change(design.recipe);
      else set({ recipe: design.recipe, design });
      return;
    } catch (error) {
      set({ problem: { kind: "code", text: (error as Error).message } });
    }
  }
  await build();
}

export const current = () => state;
