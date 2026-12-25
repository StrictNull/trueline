/** Everything that changes how a preview looks. Sent to the frame, so nothing has to load again. */
export type PreviewState = {
  theme: "light" | "dark";
  contrast: "standard" | "more";
  density: "comfortable" | "compact";
  motion: "full" | "reduced";
  dir: "ltr" | "rtl";
  /** Options for the default example of a component. */
  props?: Record<string, unknown>;
  /** A stylesheet that replaces the site's own tokens. */
  css?: string;
  /** Fonts that the stylesheet needs, by the names in lib/fonts.ts. */
  fonts?: string[];
};

export const DEFAULT_PREVIEW: PreviewState = { theme: "light", contrast: "standard", density: "comfortable", motion: "full", dir: "ltr" };
export type ToFrame = { type: "trueline:state"; show: string; state: PreviewState } | { type: "trueline:scroll"; top: number };
export type FromFrame =
  | { type: "trueline:ready" }
  /** The first state is on the screen. */
  | { type: "trueline:shown" }
  | { type: "trueline:height"; height: number }
  | { type: "trueline:scroll"; top: number }
  /** A key pressed while nothing in the frame had focus, so it is meant for the page around it. */
  | { type: "trueline:key"; key: string; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean };

/** Puts the state on the page itself, so overlays outside the example follow too. */
export function apply(state: PreviewState) {
  const root = document.documentElement;
  root.classList.toggle("dark", state.theme === "dark");
  root.dir = state.dir;
  for (const mode of ["contrast", "density", "motion"] as const) root.dataset[mode] = state[mode];
  let style = document.getElementById("trueline-preview");
  if (!style) {
    style = document.createElement("style");
    style.id = "trueline-preview";
    document.head.append(style);
  }
  if (style.textContent !== (state.css ?? "")) style.textContent = state.css ?? "";
}
