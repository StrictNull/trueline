import { Separator, type SeparatorProps } from "@/components/ui/separator";

/** A quiet line between two groups. */
export default function Example(props: SeparatorProps) {
  const vertical = props.orientation === "vertical";
  return (
    <div className={vertical ? "flex gap-stack-md text-body-sm" : "flex max-w-96 flex-col gap-stack-md text-body-sm"}>
      <p>Doors open at 18:00.</p>
      <Separator {...props} />
      <p>The concert starts at 19:00.</p>
    </div>
  );
}

/** Between short facts on one line. */
export function InARow() {
  return (
    <div className="flex items-center gap-inline-md text-body-sm">
      <span>Order 1042</span>
      <Separator orientation="vertical" />
      <span>2 tickets</span>
      <Separator orientation="vertical" />
      <span className="tabular-nums">500 kr</span>
    </div>
  );
}

/** With a word in the middle. The lines are only decoration here, so screen readers skip them. */
export function WithWord() {
  return (
    <div className="flex max-w-96 items-center gap-inline-md">
      <Separator aria-hidden className="w-auto flex-1" />
      <span className="text-label-sm text-muted-foreground">or</span>
      <Separator aria-hidden className="w-auto flex-1" />
    </div>
  );
}
