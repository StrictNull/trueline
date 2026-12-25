import { Progress, type ProgressProps } from "@/components/ui/progress";

/** How far along something is that has a known end. */
export default function Example(props: Partial<ProgressProps>) {
  return (
    <div className="max-w-form">
      <Progress label="Tickets sold" value={68} {...props} />
    </div>
  );
}

/** Says how many, when that is clearer than a percentage. */
export function Amount() {
  return (
    <div className="max-w-form">
      <Progress label="Importing guests" value={86} max={214} valueText="86 of 214" />
    </div>
  );
}

/** The end is not known, so the bar only shows that something is happening. */
export function UnknownEnd() {
  return (
    <div className="max-w-form">
      <Progress label="Waiting for the bank" value={null} />
    </div>
  );
}
