"use client";

import { CalendarDays, ChevronLeft, Heart, Ticket, UserRound } from "lucide-react";
import { useState } from "react";
import { Button, ButtonLink } from "@/components/ui/button";
import {
  Sheet,
  SheetBody,
  SheetClose,
  SheetContent,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";
import { Toaster, toast } from "@/components/ui/toast";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";

const TICKETS = [
  { guest: "Leila", row: "C", chair: 14, number: "LT27-4F9K-2418", seed: 2418 },
  { guest: "Omar", row: "C", chair: 15, number: "LT27-7QMD-2418", seed: 7731 },
];

const TERMS = [
  ["Coming in", "Show the code at the boardwalk from 17:20. It works once, and after that you get a wristband."],
  ["Money back", "Return the ticket yourself until 8 May. The money is on your card within five days."],
  ["Giving it away", "Send the ticket to someone else from this page. The old code stops working at once."],
  ["Wind and weather", "We play in rain. If the wind is too strong, the concert moves to the Rope Works and your chair moves with it."],
  ["The water", "Everyone leaves the sand by 23:10. Please go when the crew asks you to."],
];

const TABS = [
  { label: "Events", href: "#events", Icon: CalendarDays },
  { label: "Saved", href: "#saved", Icon: Heart },
  { label: "Tickets", href: "#tickets", Icon: Ticket, current: true },
  { label: "Profile", href: "#profile", Icon: UserRound },
];

export default function Phone() {
  const [guest, setGuest] = useState(TICKETS[0]!.guest);
  const ticket = TICKETS.find((other) => other.guest === guest)!;
  return (
    <div className="bg-muted text-foreground">
      <div className="mx-auto flex min-h-svh max-w-md flex-col">
        <header className="flex items-center gap-inline-sm p-2">
          <ButtonLink href="#tickets" variant="ghost" iconOnly aria-label="Back to your tickets">
            <ChevronLeft aria-hidden className="rtl:-scale-x-100" />
          </ButtonLink>
          <p className="flex-1 text-label-md">Order 2418</p>
          <ToggleGroup
            variant="segmented"
            size="sm"
            aria-label="Whose ticket"
            className="me-2"
            value={[guest]}
            onValueChange={([next]) => setGuest(next!)}
          >
            {TICKETS.map((other) => (
              <ToggleGroupItem key={other.guest} value={other.guest}>
                {other.guest}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </header>

        <main className="flex flex-1 flex-col gap-stack-md px-4 pb-stack-lg">
          <article aria-labelledby="event" className="flex flex-1 flex-col">
            <div className="relative overflow-hidden rounded-t-card bg-primary p-gutter pb-20 text-primary-foreground">
              <h1 id="event" className="text-display-md">
                Low Tide
              </h1>
              <p className="mt-stack-sm text-body-lg">
                Saturday 22 May, 17:40
                <br />
                Fjærevik Sands
              </p>
              {/* The tide of the evening: high, low when the concert is at its middle, and high again. */}
              <svg aria-hidden viewBox="0 0 100 20" preserveAspectRatio="none" className="absolute inset-x-0 bottom-0 h-16 w-full fill-card dark:fill-inverse">
                <path d="M0 2C25 2 30 16 50 16S75 2 100 2V20H0Z" />
              </svg>
            </div>

            {/* Always dark on light, because scanners cannot read it the other way round. */}
            <div className="relative -mt-px flex flex-1 flex-col items-center justify-center gap-stack-md bg-card px-gutter pb-gutter text-card-foreground dark:bg-inverse dark:text-inverse-foreground">
              <Code ticket={ticket.number} seed={ticket.seed} />
              <p className="text-code-md">{ticket.number}</p>
            </div>

            <div className="relative rounded-b-card bg-card px-gutter pt-gutter pb-gutter text-card-foreground">
              <div aria-hidden className="absolute inset-x-4 top-0 border-border-strong border-dashed border-t-thick" />
              <span aria-hidden className="absolute start-0 top-0 h-6 w-3 -translate-y-1/2 rounded-e-full bg-muted" />
              <span aria-hidden className="absolute end-0 top-0 h-6 w-3 -translate-y-1/2 rounded-s-full bg-muted" />
              <dl className="flex justify-between gap-inline-md">
                {[
                  ["Gate", "Boardwalk"],
                  ["Row", ticket.row],
                  ["Chair", ticket.chair],
                ].map(([name, value]) => (
                  <div key={name}>
                    <dt className="text-body-sm text-muted-foreground">{name}</dt>
                    <dd className="text-title-md">{value}</dd>
                  </div>
                ))}
              </dl>
            </div>
          </article>

          <div className="flex flex-wrap gap-inline-md">
            <Sheet>
              <SheetTrigger render={<Button variant="secondary" size="lg" className="flex-1" />}>Read the terms</SheetTrigger>
              <SheetContent side="bottom" className="mx-auto max-w-md">
                <SheetHeader>
                  <SheetTitle>Terms for this ticket</SheetTitle>
                  <SheetDescription>Low Tide, Saturday 22 May 2027</SheetDescription>
                </SheetHeader>
                <SheetBody>
                  <dl className="flex flex-col gap-stack-md">
                    {TERMS.map(([name, text]) => (
                      <div key={name}>
                        <dt className="text-label-lg">{name}</dt>
                        <dd className="mt-1 text-body-sm text-muted-foreground">{text}</dd>
                      </div>
                    ))}
                  </dl>
                </SheetBody>
                <SheetFooter>
                  <SheetClose render={<Button size="lg" className="w-full" />}>Back to the ticket</SheetClose>
                </SheetFooter>
              </SheetContent>
            </Sheet>
            <Button size="lg" className="flex-1" onClick={() => toast({ status: "success", title: `${guest}’s ticket is in your wallet` })}>
              Add to wallet
            </Button>
          </div>
        </main>

        {/* The scroll padding of the page keeps what gets focus out from under this bar. */}
        <nav aria-label="Main menu" className="sticky bottom-0 z-sticky border-border border-t-thin bg-background [html:has(&)]:scroll-pb-20">
          <ul className="grid grid-cols-4">
            {TABS.map(({ label, href, Icon, current }) => (
              <li key={label}>
                <a
                  href={href}
                  aria-current={current && "page"}
                  className="relative flex flex-col items-center gap-1 py-inset-sm text-label-sm text-muted-foreground outline-none transition-control hover:text-foreground focus-visible:-outline-offset-2 focus-visible:outline-focus focus-visible:outline-ring focus-visible:outline-solid aria-[current=page]:text-foreground aria-[current=page]:before:absolute aria-[current=page]:before:inset-x-4 aria-[current=page]:before:top-0 aria-[current=page]:before:border-primary aria-[current=page]:before:border-t-thick"
                >
                  <Icon aria-hidden className="size-icon-lg" />
                  {label}
                </a>
              </li>
            ))}
          </ul>
        </nav>
        <Toaster className="bottom-24 sm:bottom-24" />
      </div>
    </div>
  );
}

const SIZE = 29;
const inCorner = (x: number, y: number) => (x < 8 && y < 8) || (x >= SIZE - 8 && y < 8) || (x < 8 && y >= SIZE - 8);

/** Looks like a QR code, but holds no data. Draw a real one with a library, from the number of the ticket. */
function pattern(seed: number) {
  let state = seed;
  let path = "";
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      state = (state * 48271) % 2147483647;
      if (state % 100 < 48 && !inCorner(x, y)) path += `M${x} ${y}h1v1h-1Z`;
    }
  }
  return path;
}

function Code({ ticket, seed }: { ticket: string; seed: number }) {
  return (
    <svg
      role="img"
      aria-label={`Code to scan for ticket ${ticket}`}
      viewBox={`0 0 ${SIZE} ${SIZE}`}
      shapeRendering="crispEdges"
      className="w-full max-w-64 fill-current"
    >
      <path d={pattern(seed)} />
      {[
        [0, 0],
        [SIZE - 7, 0],
        [0, SIZE - 7],
      ].map(([x, y]) => (
        <path key={`${x}-${y}`} fillRule="evenodd" d={`M${x} ${y}h7v7h-7Zm1 1v5h5v-5Zm1 1h3v3h-3Z`} />
      ))}
    </svg>
  );
}
