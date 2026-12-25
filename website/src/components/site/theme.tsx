import { Moon, Sun } from "lucide-react";

/** Runs before the first paint, so the page never flashes in the wrong theme. */
export const THEME_SCRIPT = `(()=>{let t;try{t=localStorage.theme}catch{}
if(t?t==="dark":matchMedia("(prefers-color-scheme:dark)").matches)document.documentElement.classList.add("dark")})()`;

export function ThemeToggle({ className }: { className?: string }) {
  return (
    <button
      type="button"
      aria-label="Switch between light and dark"
      className={className}
      onClick={() => {
        const dark = document.documentElement.classList.toggle("dark");
        try {
          localStorage.theme = dark ? "dark" : "light";
        } catch {
          // Private windows may refuse storage. The switch still works for this page.
        }
      }}
    >
      <Moon aria-hidden className="size-icon-md dark:hidden" />
      <Sun aria-hidden className="hidden size-icon-md dark:block" />
    </button>
  );
}
