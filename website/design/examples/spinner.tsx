import { Spinner, type SpinnerProps } from "@/components/ui/spinner";

/** Something is happening, and it is over soon. */
export default function Example(props: SpinnerProps) {
  return <Spinner {...props} />;
}

/** Says what is being waited for. */
export function WithText() {
  return <Spinner>Checking tickets</Spinner>;
}

/** In the middle of an area that is still empty. */
export function InAnArea() {
  return (
    <div className="grid h-40 place-items-center rounded-card border border-thin border-border">
      <Spinner size="lg" label="Loading orders" />
    </div>
  );
}
