/** Token paths in the words of someone who looks at a screen. */
const PLACES: Record<string, string> = {
  "surface.page": "on the page",
  "surface.raised": "on cards",
  "surface.field": "in fields",
  "surface.sunken": "on grey areas",
  "surface.overlay": "in menus",
  "surface.inverse": "in hints",
  "surface.selected": "in a chosen row",
  "sidebar.bg": "in the sidebar",
  "sidebar.accent": "on the current page in the sidebar",
};
/** Backgrounds that are a part of something, for what stands on them. */
const BEHIND: Record<string, string> = {
  "action.ghost.bg-hover": "on a quiet button under the pointer",
  "status.danger.bg": "on an error message",
};
const THINGS: Record<string, string> = {
  "text.default": "Text",
  "text.muted": "Quiet text",
  "text.link": "Links",
  "text.link-visited": "Visited links",
  "text.on-inverse": "Text",
  "text.on-overlay": "Text",
  "text.on-raised": "Text",
  "text.on-selected": "Text",
  "border.control": "Edges of controls",
  "border.strong": "Strong lines",
  "focus.ring": "The focus ring",
  marker: "Marks for what is chosen",
  "chart.axis": "Chart labels",
  "sidebar.fg": "Text",
  "sidebar.ring": "The focus ring",
};
const BUTTONS: Record<string, string> = { primary: "The main button", secondary: "The second button", ghost: "The quiet button", danger: "The delete button" };
const STATES: Record<string, string> = { bg: "", "bg-hover": ", under the pointer", "bg-pressed": ", pressed" };
const STATUSES: Record<string, string> = { danger: "Error", warning: "Warning", success: "Success", info: "Information" };
const PAIRS: Record<string, string> = {
  "selection.fg": "Marked text",
  "sidebar.accent-fg": "The current page in the sidebar",
  "sidebar.primary-fg": "The main button in the sidebar",
};

/** `color.text.muted` on `color.surface.page` becomes "Quiet text on the page". */
export function pairName(foreground: string, background: string) {
  const [front, back] = [foreground, background].map((path) => path.replace("color.", ""));
  const [kind, which, part] = front!.split(".") as [string, string, string?];
  if (PAIRS[front!]) return PAIRS[front!]!;
  const place = PLACES[back!];
  if (kind === "action") return BUTTONS[which]! + (place ? ` ${place}` : STATES[back!.split(".")[2]!]);
  if (kind === "status") return `${STATUSES[which]} ${part === "on-solid" ? "badges" : place ? `text ${place}` : "messages"}`;
  return `${THINGS[front!] ?? front} ${place ?? BEHIND[back!] ?? `on ${back}`}`;
}
