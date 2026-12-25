import { ArrowRight } from "lucide-react";
import { Link, type LinkProps } from "@/components/ui/link";

/** In running text, a link is always underlined. */
export default function Example(props: LinkProps) {
  return props.variant === "standalone" ? (
    <Link href="#orders" {...props}>
      View all orders
    </Link>
  ) : (
    <p className="max-w-reading text-body-md">
      Guests can move their ticket to someone else. Read more about{" "}
      <Link href="#moving-tickets" {...props}>
        moving tickets
      </Link>{" "}
      before the event starts.
    </p>
  );
}

/** On its own line, a link does not need the underline until you point at it. */
export function Standalone() {
  return (
    <Link href="#orders" variant="standalone">
      View all orders
      <ArrowRight aria-hidden className="rtl:-scale-x-100" />
    </Link>
  );
}

/** Leaves the product and opens in a new tab. The arrow shows it, and screen readers say it. */
export function External() {
  return (
    <div className="flex flex-col gap-stack-md">
      <p className="max-w-reading text-body-md">
        Payments follow the rules from{" "}
        <Link href="https://example.com/payments" external>
          the payment provider
        </Link>
        , and they may change.
      </p>
      <Link href="https://example.com/status" variant="standalone" external>
        Service status
      </Link>
    </div>
  );
}
