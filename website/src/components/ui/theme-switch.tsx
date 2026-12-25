"use client";

import { Monitor, Moon, Sun } from "lucide-react";
import { type ComponentProps, type HTMLAttributes, useSyncExternalStore } from "react";
import { cn } from "@/lib/trueline";
import { Button } from "@/components/ui/button";
import { Menu, MenuContent, MenuRadioGroup, MenuRadioItem, MenuTrigger } from "@/components/ui/menu";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";

export type Theme = "light" | "dark";
export type ThemeChoice = Theme | "system";

const KEY = "theme";

/**
 * Sets the theme before the first paint, and follows the system on pages without a switch.
 * Copy the text between the backticks to a `<script>` in the head of index.html, before the styles.
 */
export const themeScript = `(()=>{const c=document.documentElement.classList,m=matchMedia("(prefers-color-scheme:dark)"),f=()=>{let t;try{t=localStorage.getItem("theme")}catch{}const d=t==="dark"||t!=="light"&&m.matches;c.toggle("dark",d);c.toggle("light",!d)};f();m.addEventListener("change",f);addEventListener("storage",f)})()`;

/** The same for frameworks that render the head with React. Put `suppressHydrationWarning` on `<html>`, because the script changes it. */
export function ThemeScript(props: Omit<ComponentProps<"script">, "children" | "dangerouslySetInnerHTML">) {
  // Browsers hide the nonce from scripts, so React would see a difference.
  return <script suppressHydrationWarning {...props} dangerouslySetInnerHTML={{ __html: themeScript }} />;
}

// Kept here as well, so the switch works for this visit when storage is blocked.
let chosen: ThemeChoice | undefined;
const listeners = new Set<() => void>();

function stored(): ThemeChoice {
  try {
    const value = localStorage.getItem(KEY);
    return value === "light" || value === "dark" ? value : "system";
  } catch {
    return "system";
  }
}

const systemDark = () => matchMedia("(prefers-color-scheme: dark)");
const getChoice = () => (chosen ??= stored());
function getTheme(): Theme {
  const choice = getChoice();
  if (choice !== "system") return choice;
  return systemDark().matches ? "dark" : "light";
}

function apply() {
  // Otherwise every colour on the page fades at its own speed. A style element could be blocked by the page's security policy.
  const still = new CSSStyleSheet();
  still.replaceSync("*, ::before, ::after { transition: none !important }");
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, still];
  const theme = getTheme();
  const { classList } = document.documentElement;
  classList.toggle("dark", theme === "dark");
  classList.toggle("light", theme === "light");
  // The second frame comes after the new colours are on the screen.
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter((sheet) => sheet !== still);
    }),
  );
  for (const listener of listeners) listener();
}

function onStorage({ key }: StorageEvent) {
  // No key means that everything was cleared.
  if (key !== KEY && key !== null) return;
  chosen = stored();
  apply();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  if (listeners.size === 1) {
    systemDark().addEventListener("change", apply);
    window.addEventListener("storage", onStorage);
    // Without the script in the head, nothing has set the theme yet.
    if (!document.documentElement.classList.contains(getTheme())) apply();
  }
  return () => {
    listeners.delete(listener);
    if (listeners.size) return;
    systemDark().removeEventListener("change", apply);
    window.removeEventListener("storage", onStorage);
  };
}

function setChoice(choice: ThemeChoice) {
  chosen = choice;
  try {
    if (choice === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, choice);
  } catch {
    // Blocked or full. The choice lasts until the page is closed.
  }
  apply();
}

/**
 * What was chosen, the theme that is shown now, and a function to choose another one.
 * On the server and while the page starts, `choice` is "system" and `theme` is undefined.
 */
export function useTheme() {
  const choice = useSyncExternalStore<ThemeChoice>(subscribe, getChoice, () => "system");
  const theme = useSyncExternalStore<Theme | undefined>(subscribe, getTheme, () => undefined);
  return { choice, theme, setChoice };
}

export type ThemeSwitchProps = Omit<HTMLAttributes<HTMLElement>, "children" | "defaultValue"> & {
  variant?: "segmented" | "icon";
  size?: "sm" | "md";
  /** Says what you choose. Names the group, or the button that opens the menu. */
  label?: string;
  lightLabel?: string;
  darkLabel?: string;
  systemLabel?: string;
};

export function ThemeSwitch({
  variant = "segmented",
  size = "md",
  label = "Theme",
  lightLabel = "Light",
  darkLabel = "Dark",
  systemLabel = "System",
  className,
  ...props
}: ThemeSwitchProps) {
  const { choice, setChoice } = useTheme();
  const choices = [
    { value: "light", text: lightLabel, Icon: Sun },
    { value: "dark", text: darkLabel, Icon: Moon },
    { value: "system", text: systemLabel, Icon: Monitor },
  ] as const;

  if (variant === "icon") {
    return (
      <Menu>
        <MenuTrigger
          render={<Button data-slot="theme-switch" variant="ghost" size={size} iconOnly aria-label={label} className={cn(className)} {...props} />}
        >
          {/* Follows the page and not the state, so it is right before React starts. */}
          <Sun aria-hidden className="dark:hidden" />
          <Moon aria-hidden className="hidden dark:block" />
        </MenuTrigger>
        <MenuContent align="end" aria-label={label}>
          <MenuRadioGroup value={choice} onValueChange={setChoice} aria-label={label}>
            {choices.map(({ value, text, Icon }) => (
              <MenuRadioItem key={value} value={value} closeOnClick>
                <Icon aria-hidden />
                {text}
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
        </MenuContent>
      </Menu>
    );
  }

  return (
    <ToggleGroup
      data-slot="theme-switch"
      variant="segmented"
      size={size}
      aria-label={label}
      value={[choice]}
      onValueChange={([value]) => setChoice(value as ThemeChoice)}
      // On a phone each choice is as wide as its word, so three of them fit.
      className={cn("max-sm:auto-cols-auto", className)}
      {...props}
    >
      {choices.map(({ value, text, Icon }) => (
        <ToggleGroupItem key={value} data-slot="theme-switch-item" value={value}>
          <Icon aria-hidden />
          {text}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}
