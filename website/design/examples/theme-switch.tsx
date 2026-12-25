import { ThemeSwitch, type ThemeSwitchProps, useTheme } from "@/components/ui/theme-switch";

/** The three choices side by side, for a settings page. The page changes at once. */
export default function Example(props: ThemeSwitchProps) {
  return <ThemeSwitch {...props} />;
}

/** One button that opens a menu, for the header of an app. It shows the theme you see now. */
export function InHeader() {
  return (
    <header className="flex w-full items-center justify-between gap-inline-md border-b-thin border-border pb-2">
      <span className="text-label-lg">Box office</span>
      <ThemeSwitch variant="icon" />
    </header>
  );
}

/** `useTheme` says what was chosen and what is shown. The theme is not known until the page has started. */
export function WithExplanation() {
  const { choice, theme } = useTheme();
  return (
    <div className="flex flex-col items-start gap-stack-md">
      <ThemeSwitch />
      <p className="text-body-sm text-muted-foreground">
        {choice === "system" ? `Follows this device${theme ? `, which is ${theme} now` : ""}.` : `Always ${choice} on this device.`}
      </p>
    </div>
  );
}

/** Every word can be translated. */
export function Translated() {
  return <ThemeSwitch label="Utseende" lightLabel="Lyst" darkLabel="Mørkt" systemLabel="System" lang="nb" />;
}
