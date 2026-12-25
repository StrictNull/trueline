import { Button } from "@/components/ui/button";
import { Toaster, type ToasterProps, toast } from "@/components/ui/toast";

/** Says that something worked. It leaves by itself, but waits while the pointer or focus is on it. */
export default function Example(props: ToasterProps) {
  return (
    <>
      <Button
        variant="secondary"
        onClick={() => toast({ status: "success", title: "Event published", description: "Guests can buy tickets now." })}
      >
        Publish event
      </Button>
      {/* Once per app, near the root. */}
      <Toaster {...props} />
    </>
  );
}

/** With an action it stays until someone presses it or closes it. */
export function WithAction() {
  return (
    <Button
      variant="secondary"
      onClick={() =>
        toast({
          status: "info",
          title: "Order archived",
          action: { label: "Undo", onPress: () => toast({ status: "success", title: "Order is back in the list" }) },
        })
      }
    >
      Archive order
    </Button>
  );
}

/** A warning leaves by itself. Danger stays until it is closed. */
export function Statuses() {
  return (
    <div className="flex flex-wrap gap-inline-md">
      <Button
        variant="secondary"
        onClick={() => toast({ status: "warning", title: "Almost sold out", description: "12 of 250 tickets are left." })}
      >
        Show warning
      </Button>
      <Button
        variant="secondary"
        onClick={() =>
          toast({
            status: "danger",
            title: "Refund failed",
            description: "The bank did not answer. The order has not changed.",
            action: { label: "Try again", onPress: () => {} },
          })
        }
      >
        Show failure
      </Button>
    </div>
  );
}
