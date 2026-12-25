import { Kbd, type KbdProps } from "@/components/ui/kbd";

/** The name of one key. */
export default function Example(props: KbdProps) {
  return <Kbd {...props}>Esc</Kbd>;
}

/** One box for each key. Give a symbol a name, because screen readers often skip symbols. */
export function Combination() {
  return (
    <span className="inline-flex gap-1">
      <Kbd label="Command">⌘</Kbd>
      <Kbd label="Shift">⇧</Kbd>
      <Kbd>P</Kbd>
    </span>
  );
}

/** Inside a sentence. */
export function InText() {
  return (
    <p className="max-w-reading text-body-sm">
      Press <Kbd>Ctrl</Kbd> <Kbd>K</Kbd> to search, or <Kbd>Esc</Kbd> to close the search again.
    </p>
  );
}
