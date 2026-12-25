"use client";

import { ChevronLeft } from "lucide-react";
import { Avatar } from "@/components/ui/avatar";
import { Callout, CalloutDescription, CalloutTitle } from "@/components/ui/callout";
import { Link } from "@/components/ui/link";
import { Separator } from "@/components/ui/separator";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";

const PARTS = [
  ["water", "Start with the water, not the date"],
  ["walk", "Walk it before you draw it"],
  ["numbers", "How many people a beach can hold"],
  ["evening", "The evening itself"],
  ["next", "What we changed for next time"],
] as const;

const PLAN = [
  ["17:20", "90 m", "Gate opens at the boardwalk"],
  ["17:40", "120 m", "First guests on the sand"],
  ["20:24", "480 m", "Low tide, the quiet set starts"],
  ["22:15", "270 m", "Chairs and speakers go back"],
  ["23:10", "120 m", "Last person off the sand"],
];

export default function Article() {
  return (
    <div className="@container min-h-svh bg-background text-foreground">
      <header className="mx-auto flex max-w-content items-center justify-between gap-gutter px-gutter py-stack-md">
        <Link href="#guides" variant="standalone" className="text-foreground">
          <ChevronLeft aria-hidden className="rtl:-scale-x-100" />
          All guides
        </Link>
        <Link href="#subscribe" variant="standalone">
          Get new guides by email
        </Link>
      </header>

      <main className="mx-auto max-w-content px-gutter pb-section">
        <article>
          <header className="pt-stack-lg @4xl:pt-16">
            <h1 className="max-w-[17ch] text-balance text-display-md">How to hold a concert on the sea floor</h1>
            <div className="mt-stack-lg flex flex-wrap items-center gap-inline-md text-body-sm">
              <Avatar aria-hidden name="Tomasz Wilk" />
              <p>
                <span className="font-medium">Tomasz Wilk</span>
                <br />
                <span className="text-muted-foreground">
                  <time dateTime="2027-06-08">8 June 2027</time>, four minutes to read
                </span>
              </p>
            </div>
          </header>

          <Tide />

          <div className="grid gap-x-12 gap-y-stack-lg @4xl:grid-cols-12">
            <nav aria-labelledby="parts" className="@4xl:col-span-3">
              <div className="@4xl:sticky @4xl:top-stack-lg">
                <h2 id="parts" className="mb-stack-sm text-heading-sm">
                  In this guide
                </h2>
                <ol>
                  {PARTS.map(([id, name]) => (
                    <li key={id}>
                      <Link href={`#${id}`} variant="standalone" className="py-1 text-muted-foreground hover:text-foreground">
                        {name}
                      </Link>
                    </li>
                  ))}
                </ol>
              </div>
            </nav>

            <div className="flex max-w-reading flex-col gap-stack-md text-pretty text-body-lg @4xl:col-span-8">
              <p>
                In May, 1,140 people stood where fish had been swimming the same morning. They listened to a string quartet, ate soup out of
                paper cups, and were gone again before the water was. This is how we planned it, and what we got wrong.
              </p>

              <Part id="water" />
              <p>
                A normal event starts with a date. This one starts with a table. The sea goes out twice a day, but not equally far, and only a
                few evenings each spring give you enough time. The largest tides come a day or two after a full moon or a new moon, so begin
                there and work backwards.
              </p>
              <p>
                We look for three things: low water between 19:30 and 21:00, at least five hours of dry sand, and a Friday or a Saturday. In
                2027 that left two evenings. One of them was the day of the <Link href="#school-choirs">school choir meeting</Link>, so in the
                end the moon chose the date and we only wrote it down.
              </p>
              <Callout>
                <CalloutTitle>Use the official tide table</CalloutTitle>
                <CalloutDescription>
                  Apps round the numbers, and wind can move low water by half an hour. Ask the harbour master for the table, and ask again the
                  week before.
                </CalloutDescription>
              </Callout>

              <Part id="walk" />
              <p>
                From the shore, a dry seabed looks like a floor. It is not. Some of it carries a van, some of it takes your boot and keeps it.
                We walked the beach at four low tides, with a stick, a phone and a bag of flags, and marked where the ground was firm.
              </p>
              <ul className="flex list-disc flex-col gap-stack-sm ps-gutter marker:text-muted-foreground">
                <li>Put the stage where the sand has ripples. Ripples mean it drains well.</li>
                <li>Keep a straight line from the stage to the way out, and keep it free.</li>
                <li>Everything that weighs more than two people can lift stays on the boardwalk.</li>
              </ul>

              <blockquote className="my-stack-lg border-primary border-s-thick ps-gutter">
                <p className="text-balance text-title-lg">You cannot ask the sea for ten more minutes. That made every other decision easy.</p>
                <footer className="mt-stack-md text-body-sm text-muted-foreground">Ngozi Eze, who ran the gate</footer>
              </blockquote>

              <Part id="numbers" />
              <p>
                There is room for five thousand people on Fjærevik Sands. We sold 1,200 tickets. The number does not come from the beach, it
                comes from the boardwalk: it is three metres wide, and everyone has to be able to leave over it in twenty minutes. Count the
                way out first, and the rest follows.
              </p>

              <Part id="evening" />
              <p>
                We wrote one plan with one column that nobody could change: how far away the water is. The crew carried it on a card around
                their necks.
              </p>
              <div className="my-stack-md">
                <Table caption="The plan on the card">
                  <TableHeader>
                    <TableRow>
                      <TableHead>Time</TableHead>
                      <TableHead numeric>Water</TableHead>
                      <TableHead>What happens</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {PLAN.map(([time, water, what]) => (
                      <TableRow key={time}>
                        <TableCell className="tabular-nums">{time}</TableCell>
                        <TableCell numeric>{water}</TableCell>
                        <TableCell>{what}</TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </div>
              <p>
                At 22:40 a small girl told the crew that the sea was back. She was right, and four minutes early. We played the last song
                anyway, and most people danced it with wet shoes.
              </p>

              <Part id="next" />
              <p>
                Two things. We will sell the chairs on the boardwalk first to people who need them, and only then to everyone else. And we will
                buy a second soup boat. The queue for the first one was the only part of the evening that felt longer than the tide.
              </p>
              <p>
                The whole plan, with the map, the budget and the card, is free to copy.{" "}
                <Link href="#plan">Download the plan for Low Tide</Link> and change what you need. If you hold a concert somewhere stranger than
                this, <Link href="mailto:tomasz@harbour.example">write to me</Link>. I would like to come.
              </p>

              <Separator className="my-stack-lg" />
              <nav aria-label="More guides" className="flex flex-col gap-stack-sm">
                <h2 className="text-heading-md">Read next</h2>
                <p>
                  <Link href="#gate">A gate that lets in twenty people a minute</Link>
                </p>
                <p>
                  <Link href="#refunds">What to write when you have to cancel</Link>
                </p>
              </nav>
            </div>
          </div>
        </article>
      </main>
    </div>
  );
}

function Part({ id }: { id: (typeof PARTS)[number][0] }) {
  return (
    <h2 id={id} className="mt-stack-lg scroll-mt-stack-lg text-balance text-title-lg">
      {PARTS.find((part) => part[0] === id)![1]}
    </h2>
  );
}

/** The water of one day: high, low, high. The concert fits in the dry part. */
function Tide() {
  return (
    <figure className="my-12">
      <div className="relative h-56 overflow-hidden rounded-card bg-muted @4xl:h-80">
        <svg aria-hidden viewBox="0 0 100 100" preserveAspectRatio="none" className="absolute inset-0 size-full">
          <path d="M0 12C18 12 32 86 50 86S82 12 100 12V100H0Z" className="fill-primary" />
        </svg>
        <div aria-hidden className="absolute inset-y-0 start-1/2 border-foreground border-s-thin" />
        <p className="absolute start-1/2 top-inset-md ps-3 text-label-md">
          Low water
          <br />
          20:24
        </p>
      </div>
      <figcaption className="mt-stack-sm text-body-sm text-muted-foreground">
        The sea at Fjærevik on 22 May, from one high water to the next. We had the five and a half hours in the middle.
      </figcaption>
    </figure>
  );
}
