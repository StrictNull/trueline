import { Plus, Trash2 } from "lucide-react";
import { Button, ButtonLink, type ButtonProps } from "@/components/ui/button";

/** The main action on a screen starts with a verb. */
export default function Example({ iconOnly, ...props }: ButtonProps) {
  return iconOnly ? (
    <Button iconOnly aria-label="Add event" {...props}>
      <Plus aria-hidden />
    </Button>
  ) : (
    <Button {...props}>Save changes</Button>
  );
}

/** An icon goes before the label. It repeats what the label says, so screen readers skip it. */
export function WithIcon() {
  return (
    <div className="flex flex-wrap gap-inline-md">
      <Button>
        <Plus aria-hidden />
        Add event
      </Button>
      <Button variant="danger">
        <Trash2 aria-hidden />
        Delete event
      </Button>
    </div>
  );
}

/** Goes to another page, so it is a link. It only looks like a button. */
export function AsLink() {
  return (
    <ButtonLink href="#orders" variant="secondary">
      View orders
    </ButtonLink>
  );
}
