"use client";

import { CalendarDays, ChartColumn, CircleCheck, Ellipsis, ScanLine, Settings, Ticket, Users } from "lucide-react";
import { type PointerEvent, type ReactNode, useRef, useState } from "react";
import { Avatar } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Command, CommandTrigger } from "@/components/ui/command";
import { EmptyState, EmptyStateDescription, EmptyStateIcon, EmptyStateTitle } from "@/components/ui/empty-state";
import { Link } from "@/components/ui/link";
import { Menu, MenuContent, MenuDangerItem, MenuItem, MenuSeparator, MenuTrigger } from "@/components/ui/menu";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarHeader,
  SidebarLink,
  SidebarProvider,
  SidebarText,
  SidebarTrigger,
} from "@/components/ui/sidebar";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { Toaster, toast } from "@/components/ui/toast";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";

const TICKETS = [
  { name: "Standard", sold: 512, of: 800 },
  { name: "Under 20", sold: 163, of: 250 },
  { name: "Boardwalk chair", sold: 131, of: 150 },
];

/** Tickets sold in total, by days since sales opened on 1 March. The event is on day 82. */
const SALES: { day: number; date: string; now?: number; before: number }[] = [
  { day: 0, date: "1 March", now: 0, before: 0 },
  { day: 6, date: "7 March", now: 182, before: 140 },
  { day: 13, date: "14 March", now: 268, before: 214 },
  { day: 20, date: "21 March", now: 331, before: 270 },
  { day: 27, date: "28 March", now: 386, before: 322 },
  { day: 34, date: "4 April", now: 451, before: 381 },
  { day: 41, date: "11 April", now: 538, before: 463 },
  { day: 48, date: "18 April", now: 640, before: 560 },
  { day: 55, date: "25 April", now: 770, before: 716 },
  { day: 57, date: "27 April", now: 806, before: 748 },
  { day: 62, date: "2 May", before: 826 },
  { day: 69, date: "9 May", before: 947 },
  { day: 76, date: "16 May", before: 1052 },
  { day: 82, date: "22 May", before: 1140 },
];
const TODAY = 9;
const PLACES = 1200;
const LAST_DAY = 82;

type Status = "Paid" | "Declined" | "Refunded";
const ORDERS: { id: number; guest: string; tickets: string; amount: number; time: string; status: Status }[] = [
  { id: 2418, guest: "Leila Haddad", tickets: "2 boardwalk", amount: 1480, time: "14:52", status: "Paid" },
  { id: 2417, guest: "Mateusz Nowak", tickets: "4 standard", amount: 1960, time: "14:31", status: "Paid" },
  { id: 2416, guest: "Grace Adeyemi", tickets: "1 standard, 2 under 20", amount: 1070, time: "13:08", status: "Paid" },
  { id: 2415, guest: "Henrik Aasen", tickets: "2 standard", amount: 980, time: "12:47", status: "Declined" },
  { id: 2414, guest: "Pham Thi Minh", tickets: "3 under 20", amount: 870, time: "11:20", status: "Paid" },
  { id: 2413, guest: "Carmen Ruiz", tickets: "2 standard", amount: 980, time: "10:02", status: "Refunded" },
  { id: 2412, guest: "Oskar Lie", tickets: "1 boardwalk", amount: 740, time: "09:16", status: "Paid" },
];
const LOOKS = { Paid: "success", Declined: "danger", Refunded: "neutral" } as const;

const PROBLEMS = [
  {
    id: 2415,
    title: "Henrik Aasen’s card was declined",
    text: "2 standard tickets are held for him until 18:00 today.",
    action: "Send a new payment link",
    done: "Payment link sent to Henrik Aasen",
  },
  {
    id: 2371,
    title: "Yusuf Demir wants his money back",
    text: "He bought 3 standard tickets nine days ago. Your rules give him 14 days.",
    action: "Refund 1,470 kr",
    done: "1,470 kr is on its way to Yusuf Demir",
  },
  {
    id: 2290,
    title: "Fjærevik School has not paid",
    text: "The invoice for 28 tickets, 8,120 kr, was due on Friday 23 April.",
    action: "Send a reminder",
    done: "Reminder sent to Fjærevik School",
  },
];

const number = (value: number) => value.toLocaleString("en-GB");
const open = (label: string) => ({ id: label, label, onSelect: () => toast({ title: `Opens ${label}` }) });

export default function Dashboard() {
  return (
    <SidebarProvider>
      <Sidebar>
        <SidebarHeader>
          <span className="grid size-control-md shrink-0 place-items-center rounded-control bg-sidebar-primary text-sidebar-primary-foreground">
            <Ticket aria-hidden className="size-icon-md" />
          </span>
          <SidebarText>Harbour Events</SidebarText>
        </SidebarHeader>
        <SidebarContent>
          <SidebarGroup>
            <SidebarLink href="#events" icon={<CalendarDays aria-hidden />} label="Events" current />
            <SidebarLink href="#orders" icon={<Ticket aria-hidden />} label="Orders" badge={3} />
            <SidebarLink href="#guests" icon={<Users aria-hidden />} label="Guests" />
            <SidebarLink href="#check-in" icon={<ScanLine aria-hidden />} label="Check-in" />
          </SidebarGroup>
          <SidebarGroup label="Organisation">
            <SidebarLink href="#reports" icon={<ChartColumn aria-hidden />} label="Reports" />
            <SidebarLink href="#settings" icon={<Settings aria-hidden />} label="Settings" />
          </SidebarGroup>
        </SidebarContent>
        <SidebarFooter>
          <Avatar aria-hidden name="Ada Berg" />
          <SidebarText>Ada Berg</SidebarText>
        </SidebarFooter>
      </Sidebar>

      <div className="flex min-w-0 flex-1 flex-col bg-background text-foreground">
        {/* The scroll padding of the page keeps what gets focus out from under this bar. */}
        <header className="sticky top-0 z-sticky flex items-center gap-inline-md border-border border-b-thin bg-background p-2 pe-gutter [html:has(&)]:scroll-pt-16">
          <SidebarTrigger />
          <p className="min-w-0 flex-1 truncate text-label-md">Low Tide</p>
          <Command
            label="Search orders and guests"
            groups={[
              { label: "Guests", items: ORDERS.map((order) => open(order.guest)) },
              { label: "Pages", items: ["Orders", "Guests", "Check-in", "Settings"].map(open) },
            ]}
          >
            <CommandTrigger className="max-w-36 sm:max-w-64">Search</CommandTrigger>
          </Command>
        </header>

        <main className="@container mx-auto flex w-full max-w-wide flex-col gap-12 px-gutter py-stack-lg @5xl:py-12">
          <Headline />
          <div className="grid gap-x-12 gap-y-12 @5xl:grid-cols-[2fr_1fr]">
            <Sales />
            <Problems />
          </div>
          <Orders />
        </main>
      </div>
      <Toaster />
    </SidebarProvider>
  );
}

/** The day in two sentences, and one bar as long as the whole beach. */
function Headline() {
  return (
    <section className="flex flex-col gap-stack-lg">
      <div className="flex flex-col gap-stack-md">
        <h1 className="max-w-[24ch] text-balance text-display-md">806 of 1,200 tickets are sold, with 25 days to go</h1>
        <p className="max-w-reading text-pretty text-body-lg text-muted-foreground">
          That is 58 more than last year on the same day, and 395,090 kr so far. The chairs on the boardwalk go first: only 19 are
          left.
        </p>
      </div>
      <ul className="flex flex-col gap-x-1 gap-y-stack-md @2xl:flex-row">
        {TICKETS.map(({ name, sold, of }) => (
          <li key={name} className="flex min-w-0 basis-0 flex-col gap-2" style={{ flexGrow: of }}>
            <div aria-hidden className="h-6 overflow-hidden rounded-sm bg-muted @2xl:h-14">
              <div className="h-full bg-chart-1" style={{ width: `${(sold / of) * 100}%` }} />
            </div>
            <p className="flex flex-wrap justify-between gap-x-inline-md text-body-sm text-muted-foreground tabular-nums @2xl:flex-col">
              <span className="font-medium text-foreground">{name}</span>
              <span>
                {sold} of {of}
              </span>
            </p>
          </li>
        ))}
      </ul>
    </section>
  );
}

const left = (day: number) => (day / LAST_DAY) * 100;
const top = (sold: number) => 100 - (sold / PLACES) * 100;
const path = (points: { day: number; sold: number }[]) => points.map(({ day, sold }, i) => `${i ? "L" : "M"}${left(day)} ${top(sold)}`).join("");
const NOW = SALES.flatMap(({ day, now }) => (now === undefined ? [] : [{ day, sold: now }]));
const BEFORE = SALES.map(({ day, before }) => ({ day, sold: before }));

function Sales() {
  const [view, setView] = useState("chart");
  return (
    <section aria-labelledby="sales" className="flex min-w-0 flex-col gap-stack-lg">
      <div className="flex flex-wrap items-start justify-between gap-inline-md">
        <div>
          <h2 id="sales" className="text-title-md">
            Tickets sold since 1&nbsp;March
          </h2>
          <p className="mt-1 text-body-sm text-muted-foreground">A third of last year’s tickets went in the last 25 days.</p>
        </div>
        <ToggleGroup variant="segmented" size="sm" aria-label="Show sales as" value={[view]} onValueChange={([next]) => setView(next!)}>
          <ToggleGroupItem value="chart">Chart</ToggleGroupItem>
          <ToggleGroupItem value="table">Table</ToggleGroupItem>
        </ToggleGroup>
      </div>
      {view === "chart" ? <Chart /> : <SalesTable />}
    </section>
  );
}

function Chart() {
  const [active, setActive] = useState<number>();
  const shown = SALES[active ?? TODAY]!;
  const follow = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const day = ((event.clientX - box.left) / box.width) * LAST_DAY;
    const distance = (point: { day: number }) => Math.abs(point.day - day);
    setActive(SALES.reduce((best, point, i) => (distance(point) < distance(SALES[best]!) ? i : best), 0));
  };
  return (
    // Time runs from left to right in every language, like the numbers on the axis.
    <figure dir="ltr" className="flex flex-1 flex-col gap-stack-md">
      <figcaption className="flex flex-wrap gap-x-stack-lg gap-y-1 text-body-sm tabular-nums">
        <span className="w-full font-medium @2xl:w-24">{active === undefined ? "Today" : shown.date}</span>
        <Key line="border-chart-1">
          {shown.now === undefined ? "This year is not there yet" : `${number(shown.now)} this year`}
        </Key>
        <Key line="border-chart-7 border-dashed">{number(shown.before)} last year</Key>
      </figcaption>
      <div
        role="img"
        aria-label="Line chart. This year has been ahead of last year since sales opened, and is at 806 today. Last year ended at 1,140. Choose Table to read every number."
        onPointerMove={follow}
        onPointerLeave={() => setActive(undefined)}
        className="relative min-h-72 flex-1 touch-pan-y"
      >
        {[1200, 800, 400, 0].map((value) => (
          <div key={value} className="absolute inset-x-0 border-chart-grid border-t-thin" style={{ top: `${top(value)}%` }}>
            <span className="absolute start-0 top-1 text-caption-md text-muted-foreground tabular-nums">
              {value === PLACES ? "1,200, sold out" : value || ""}
            </span>
          </div>
        ))}
        <svg aria-hidden viewBox="0 0 100 100" preserveAspectRatio="none" className="absolute inset-0 size-full overflow-visible fill-none">
          <path d={path(BEFORE)} vectorEffect="non-scaling-stroke" strokeWidth={2} strokeDasharray="4 4" className="stroke-chart-7" />
          <path d={path(NOW)} vectorEffect="non-scaling-stroke" strokeWidth={3} strokeLinejoin="round" className="stroke-chart-1" />
        </svg>
        <div className="absolute inset-y-0 border-foreground border-s-thin" style={{ insetInlineStart: `${left(shown.day)}%` }} />
        <Dot day={shown.day} sold={shown.before} className="bg-chart-7" />
        {shown.now !== undefined && <Dot day={shown.day} sold={shown.now} className="bg-chart-1" />}
      </div>
      <p aria-hidden className="flex justify-between text-caption-md text-muted-foreground">
        <span>1 March</span>
        <span>22 May, the event</span>
      </p>
    </figure>
  );
}

function Key({ line, children }: { line: string; children: ReactNode }) {
  return (
    <span className="inline-flex items-center gap-2">
      <span aria-hidden className={`w-5 border-t-thick ${line}`} />
      {children}
    </span>
  );
}

function Dot({ day, sold, className }: { day: number; sold: number; className: string }) {
  return (
    <span
      className={`absolute size-3 -translate-1/2 rounded-full border border-thick border-background ${className}`}
      style={{ insetInlineStart: `${left(day)}%`, top: `${top(sold)}%` }}
    />
  );
}

function SalesTable() {
  return (
    <Table caption="Tickets sold in total, this year and last year" captionHidden>
      <TableHeader>
        <TableRow>
          <TableHead>Date</TableHead>
          <TableHead numeric>This year</TableHead>
          <TableHead numeric>Last year</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {SALES.slice(1).map(({ date, now, before }) => (
          <TableRow key={date}>
            <TableCell>{date}</TableCell>
            <TableCell numeric>{now ?? "Not yet"}</TableCell>
            <TableCell numeric>{number(before)}</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

function Problems() {
  const [problems, setProblems] = useState(PROBLEMS);
  const heading = useRef<HTMLHeadingElement>(null);
  return (
    <section aria-labelledby="problems" className="flex flex-col">
      <h2 id="problems" ref={heading} tabIndex={-1} className="mb-stack-md rounded-sm text-title-md outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid">
        Orders that need you
      </h2>
      {problems.length === 0 && (
        <EmptyState>
          <EmptyStateIcon>
            <CircleCheck />
          </EmptyStateIcon>
          <EmptyStateTitle>Nothing needs you now</EmptyStateTitle>
          <EmptyStateDescription>New problems with orders show up here.</EmptyStateDescription>
        </EmptyState>
      )}
      <ul className="grid gap-x-12 @2xl:@max-5xl:grid-cols-3">
        {problems.map(({ id, title, text, action, done }) => (
          <li key={id} className="flex flex-col items-start gap-stack-sm border-border border-t-thin py-stack-md">
            <h3 className="text-label-lg">{title}</h3>
            <p className="text-pretty text-body-sm text-muted-foreground">{text}</p>
            <Button
              variant="secondary"
              size="sm"
              className="mt-2"
              onClick={() => {
                setProblems(problems.filter((problem) => problem.id !== id));
                // The button is gone, so the next Tab goes on from here and not from the top of the page.
                heading.current?.focus();
                toast({ status: "success", title: done });
              }}
            >
              {action}
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Orders() {
  return (
    <section aria-labelledby="orders" className="flex flex-col gap-stack-md">
      <div className="flex flex-wrap items-baseline justify-between gap-inline-md">
        <h2 id="orders" className="text-title-md">
          Orders today
        </h2>
        <Link href="#all-orders" variant="standalone">
          See all 412 orders
        </Link>
      </div>
      <Table caption="The newest orders" captionHidden>
        <TableHeader>
          <TableRow>
            <TableHead>Order</TableHead>
            <TableHead>Guest</TableHead>
            <TableHead>Tickets</TableHead>
            <TableHead>Status</TableHead>
            <TableHead numeric>Time</TableHead>
            <TableHead numeric>Amount</TableHead>
            <TableHead className="relative">
              <span className="sr-only">Actions</span>
            </TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {ORDERS.map(({ id, guest, tickets, amount, time, status }) => (
            <TableRow key={id}>
              <TableCell className="tabular-nums">
                <Link href={`#order-${id}`}>{id}</Link>
              </TableCell>
              <TableCell className="whitespace-nowrap font-medium">{guest}</TableCell>
              <TableCell className="whitespace-nowrap">{tickets}</TableCell>
              <TableCell>
                <Badge status={LOOKS[status]}>{status}</Badge>
              </TableCell>
              <TableCell numeric>{time}</TableCell>
              <TableCell numeric>{number(amount)} kr</TableCell>
              <TableCell className="py-0 text-end">
                <Menu>
                  <MenuTrigger render={<Button variant="ghost" size="sm" iconOnly aria-label={`Actions for order ${id}`} />}>
                    <Ellipsis aria-hidden />
                  </MenuTrigger>
                  <MenuContent align="end">
                    <MenuItem onClick={() => toast({ status: "success", title: `Tickets sent to ${guest} again` })}>
                      Send the tickets again
                    </MenuItem>
                    <MenuItem onClick={() => toast({ title: `Receipt for order ${id} is ready` })}>Download the receipt</MenuItem>
                    <MenuSeparator />
                    <MenuDangerItem onClick={() => toast({ status: "success", title: `${number(amount)} kr refunded to ${guest}` })}>
                      Refund the order
                    </MenuDangerItem>
                  </MenuContent>
                </Menu>
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </section>
  );
}
