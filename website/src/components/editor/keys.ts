import { useEffect } from "react";
import { shuffle } from "./shuffle";
import { redo, undo } from "./store";

type Key = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "shiftKey">;

/** Runs the command behind a key, and says whether there was one. */
export function press({ key, ctrlKey, metaKey, shiftKey }: Key) {
  const letter = ctrlKey || metaKey ? key.toLowerCase() : undefined;
  if (letter === "z") (shiftKey ? redo : undo)();
  else if (letter === "y") redo();
  else if (key === " " && !letter && !ctrlKey && !metaKey) shuffle();
  else return false;
  return true;
}

/** Undo and redo from everywhere except text fields, which have their own. The space bar only when no control has focus. */
export function useKeys() {
  useEffect(() => {
    const down = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (target.closest("input:not([type=range]), textarea, [role=dialog]")) return;
      if (event.key === " " && target !== document.body) return;
      if (press(event)) event.preventDefault();
    };
    // Before the controls, because a button that is switched off keeps all keys to itself.
    addEventListener("keydown", down, true);
    return () => removeEventListener("keydown", down, true);
  }, []);
}
