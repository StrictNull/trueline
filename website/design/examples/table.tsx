import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Card, CardAction, CardHeader, CardTitle } from "@/components/ui/card";
import { Link } from "@/components/ui/link";
import {
  Table,
  TableBody,
  TableCell,
  TableFooter,
  TableHead,
  TableHeader,
  type TableHeadProps,
  TableRow,
  type TableProps,
  type TableRowProps,
} from "@/components/ui/table";

const orders = [
  { id: 1042, guest: "Ada Berg", event: "Winter concert", status: "success", state: "Paid", tickets: 2, total: 500 },
  { id: 1041, guest: "Omar Haddad", event: "Harbour run", status: "warning", state: "Awaiting payment", tickets: 1, total: 250 },
  { id: 1040, guest: "Ingrid Solheim", event: "Winter concert", status: "success", state: "Paid", tickets: 12, total: 3000 },
  { id: 1039, guest: "Mei Tanaka", event: "Spring market", status: "info", state: "Refunded", tickets: 4, total: 1120 },
] as const;

const kroner = (amount: number) => `${amount.toLocaleString("en")} kr`;

type ExampleProps = Partial<TableProps> & Pick<TableHeadProps, "numeric" | "sort"> & Pick<TableRowProps, "selected">;

/** Amounts and counts end at the same edge. An order number is a name, so it is not `numeric`. */
export default function Example({ numeric = false, sort, selected = false, ...props }: ExampleProps) {
  return (
    <Table caption="Orders this week" {...props}>
      <TableHeader>
        <TableRow>
          <TableHead numeric={numeric}>Order</TableHead>
          <TableHead>Guest</TableHead>
          <TableHead>Status</TableHead>
          <TableHead numeric>Tickets</TableHead>
          <TableHead numeric sort={sort || undefined}>
            Total
          </TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {orders.map((order, index) => (
          <TableRow key={order.id} selected={selected && index === 1}>
            <TableCell numeric={numeric} className="tabular-nums">
              {order.id}
            </TableCell>
            <TableCell>{order.guest}</TableCell>
            <TableCell>
              <Badge status={order.status}>{order.state}</Badge>
            </TableCell>
            <TableCell numeric>{order.tickets}</TableCell>
            <TableCell numeric>{kroner(order.total)}</TableCell>
          </TableRow>
        ))}
      </TableBody>
      <TableFooter>
        <TableRow>
          <TableCell colSpan={3}>Total</TableCell>
          <TableCell numeric>{orders.reduce((sum, order) => sum + order.tickets, 0)}</TableCell>
          <TableCell numeric>{kroner(orders.reduce((sum, order) => sum + order.total, 0))}</TableCell>
        </TableRow>
      </TableFooter>
    </Table>
  );
}

/** Press a column name to sort by it, and once more to turn the order around. */
export function Sortable() {
  const [by, setBy] = useState<"guest" | "tickets" | "total">("total");
  const [down, setDown] = useState(true);
  const sorted = [...orders].sort((a, b) => {
    const order = by === "guest" ? a.guest.localeCompare(b.guest) : a[by] - b[by];
    return down ? -order : order;
  });
  const column = (name: typeof by) => ({
    sort: by === name ? (down ? ("descending" as const) : ("ascending" as const)) : ("none" as const),
    onSort: () => {
      setDown(by === name ? !down : false);
      setBy(name);
    },
  });
  return (
    <Table caption="Orders by size">
      <TableHeader>
        <TableRow>
          <TableHead {...column("guest")}>Guest</TableHead>
          <TableHead numeric {...column("tickets")}>
            Tickets
          </TableHead>
          <TableHead numeric {...column("total")}>
            Total
          </TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {sorted.map((order) => (
          <TableRow key={order.id}>
            <TableCell>{order.guest}</TableCell>
            <TableCell numeric>{order.tickets}</TableCell>
            <TableCell numeric>{kroner(order.total)}</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

/** The open order has a tint and a line at the start. `aria-current` says the same to screen readers. */
export function ChosenRow() {
  const [open, setOpen] = useState<number>(1041);
  return (
    <Table caption="Choose an order">
      <TableHeader>
        <TableRow>
          <TableHead>Order</TableHead>
          <TableHead>Guest</TableHead>
          <TableHead numeric>Total</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {orders.slice(0, 3).map((order) => (
          <TableRow key={order.id} selected={open === order.id} aria-current={open === order.id || undefined}>
            <TableCell>
              <Link href={`#order-${order.id}`} variant="standalone" onClick={() => setOpen(order.id)}>
                {order.id}
              </Link>
            </TableCell>
            <TableCell>{order.guest}</TableCell>
            <TableCell numeric>{kroner(order.total)}</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

/** Too wide for its place, so it scrolls sideways. In a card, the first and last columns line up with the title. */
export function InCard() {
  return (
    <Card className="max-w-96">
      <CardHeader>
        <CardTitle>Latest orders</CardTitle>
        <CardAction>
          <Link href="#orders" variant="standalone">
            View all
          </Link>
        </CardAction>
      </CardHeader>
      <Table caption="Latest orders" captionHidden className="[&_tr>:first-child]:ps-inset-card [&_tr>:last-child]:pe-inset-card">
        <TableHeader>
          <TableRow>
            <TableHead>Guest</TableHead>
            <TableHead>Event</TableHead>
            <TableHead>Status</TableHead>
            <TableHead numeric>Total</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {orders.map((order) => (
            <TableRow key={order.id}>
              <TableCell className="whitespace-nowrap">{order.guest}</TableCell>
              <TableCell className="whitespace-nowrap">{order.event}</TableCell>
              <TableCell>
                <Badge status={order.status}>{order.state}</Badge>
              </TableCell>
              <TableCell numeric>{kroner(order.total)}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Card>
  );
}
