import { Ticket } from "lucide-react";
import { Badge, type BadgeProps } from "@/components/ui/badge";

const words = { neutral: "Draft", success: "Paid", warning: "Awaiting payment", danger: "Payment failed", info: "Refunded" };

/** The words say what the status is. The colour and the shape only help you find it. */
export default function Example(props: BadgeProps) {
  return <Badge {...props}>{words[props.status ?? "neutral"]}</Badge>;
}

/** Every status has its own shape. Neutral has none, so the others stand out. */
export function Statuses() {
  return (
    <div className="flex flex-wrap gap-2">
      <Badge>Draft</Badge>
      <Badge status="success">Paid</Badge>
      <Badge status="warning">Awaiting payment</Badge>
      <Badge status="danger">Payment failed</Badge>
      <Badge status="info">Refunded</Badge>
    </div>
  );
}

/** Turn off the shape to use an icon of your own. */
export function WithIcon() {
  return (
    <Badge status="success" icon={false}>
      <Ticket aria-hidden />
      On sale
    </Badge>
  );
}

/** Next to a heading, it is read after the heading and not as part of it. */
export function NextToTitle() {
  return (
    <div className="flex flex-wrap items-center gap-inline-md">
      <h4 className="text-heading-md">Winter concert</h4>
      <Badge status="warning">12 tickets left</Badge>
    </div>
  );
}
