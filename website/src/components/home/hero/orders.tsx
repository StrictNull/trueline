import type { ReactNode } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";

type Status = "success" | "warning" | "neutral";
const ORDERS: readonly (readonly [number: number, guest: string, tickets: string, paid: string, status: string, tone: Status])[] = [
  [1042, "Ingrid Solheim", "2 Standard", "kr 900", "Paid", "success"],
  [1043, "Jonas Berg", "4 Student", "kr 1 160", "Paid", "success"],
  [1044, "Amara Diallo", "1 Front row", "kr 650", "Refunded", "neutral"],
  [1045, "Mateusz Nowak", "2 Standard", "kr 900", "Unpaid", "warning"],
  [1046, "Leila Haddad", "3 Standard", "kr 1 350", "Paid", "success"],
  [1047, "Oskar Lie", "1 Student", "kr 290", "Paid", "success"],
];

/** The page as the design system wants it. */
export function Orders() {
  return (
    <div className="hero-orders" aria-hidden>
      <div className="rounded-card bg-card text-card-foreground shadow-modal">
        <div className="flex items-center justify-between gap-inline-md p-inset-card">
          <div>
            <p className="text-heading-md">Winter Jazz Night</p>
            <p className="text-body-sm text-muted-foreground">Saturday 12 December, 19:00</p>
          </div>
          <div className="flex gap-inline-sm">
            <Button variant="secondary" tabIndex={-1}>
              Export
            </Button>
            <Button tabIndex={-1}>Add guest</Button>
          </div>
        </div>
        <div className="orders-row border-y-thin border-border bg-muted text-label-sm text-muted-foreground">
          <span>Order</span>
          <span>Guest</span>
          <span className="orders-wide">Tickets</span>
          <span className="text-end">Paid</span>
          <span>Status</span>
        </div>
        {ORDERS.map(([number, guest, tickets, paid, status, tone]) => (
          <div key={number} className="orders-row border-b-thin border-border text-body-sm tabular-nums">
            <span className="text-muted-foreground">{number}</span>
            <span className="text-label-md">{guest}</span>
            <span className="orders-wide">{tickets}</span>
            <span className="text-end">{paid}</span>
            <span>
              <Badge status={tone}>{status}</Badge>
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

const MONEY = ["900 kr", "1160,-", "kr 650.00", "NOK 900", "1.350 kr", "290"];

/** The same page after a few weeks of prompts. Its sizes and colours are wrong on purpose, and live in hero.css. */
export function DriftedOrders() {
  return (
    <div className="hero-orders">
      <div className="drifted">
        <div className="drifted-top">
          <div>
            <p className="drifted-title">Winter Jazz Night</p>
            <p className="drifted-date">Sat 12/12 - 7pm</p>
          </div>
          <div className="drifted-actions">
            <span className="drifted-export">export</span>
            <Note says="not in the design">
              <span className="drifted-add">Add Guest +</span>
            </Note>
          </div>
        </div>
        <div className="orders-row drifted-head">
          <span>Order</span>
          <span>Guest</span>
          <span className="orders-wide">Tickets</span>
          <span>Paid</span>
          <span>Status</span>
        </div>
        {ORDERS.map(([number, guest, tickets, , status], i) => (
          <div key={number} className="orders-row drifted-row">
            <span>#{number}</span>
            <span>{guest}</span>
            <span className="orders-wide">{tickets}</span>
            <span>{MONEY[i]}</span>
            <span>
              {i === 3 ? (
                <Note says="hard to read">
                  <span className="drifted-status">{status}</span>
                </Note>
              ) : (
                <span className="drifted-status">{status}</span>
              )}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

/** A ring drawn with a carpenter's pencil, and what is wrong inside it. */
function Note({ says, children }: { says: string; children: ReactNode }) {
  return (
    <span className="note">
      {children}
      <svg viewBox="0 0 200 80" preserveAspectRatio="none">
        <path d="M168 14C120-2 40 2 14 26-6 46 20 74 88 76c66 2 108-14 104-40C188 14 140 4 84 9" vectorEffect="non-scaling-stroke" />
      </svg>
      <b>{says}</b>
    </span>
  );
}
