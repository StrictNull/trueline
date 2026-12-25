import { Copy, Pencil, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Tooltip, type TooltipProps, TooltipProvider } from "@/components/ui/tooltip";

/** Shows the name of an icon button. The button still has the name itself, for touch and screen readers. */
export default function Example(props: Partial<Omit<TooltipProps, "children">>) {
  return (
    <Tooltip content="Edit event" {...props}>
      <Button variant="ghost" iconOnly aria-label="Edit event">
        <Pencil aria-hidden />
      </Button>
    </Tooltip>
  );
}

/** With a provider around them, only the first tooltip has to be waited for. */
export function Toolbar() {
  return (
    <TooltipProvider>
      <div className="flex gap-1">
        <Tooltip content="Edit event">
          <Button variant="ghost" iconOnly aria-label="Edit event">
            <Pencil aria-hidden />
          </Button>
        </Tooltip>
        <Tooltip content="Copy event">
          <Button variant="ghost" iconOnly aria-label="Copy event">
            <Copy aria-hidden />
          </Button>
        </Tooltip>
        <Tooltip content="Delete event">
          <Button variant="ghost" iconOnly aria-label="Delete event">
            <Trash2 aria-hidden />
          </Button>
        </Tooltip>
      </div>
    </TooltipProvider>
  );
}

/** A little more than the label says. Screen readers read it after the name. */
export function ExtraDetail() {
  return (
    <Tooltip content="Sends one email to each of the 214 guests" side="bottom">
      <Button variant="secondary">Email guests</Button>
    </Tooltip>
  );
}
