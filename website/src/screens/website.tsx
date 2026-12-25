"use client";

import { type ReactNode, useId, useState } from "react";
import { Accordion, AccordionItem, AccordionPanel, AccordionTrigger } from "@/components/ui/accordion";
import { Button, ButtonLink } from "@/components/ui/button";
import { Card, CardContent, CardFooter } from "@/components/ui/card";
import { Field, FieldDescription, FieldLabel, FieldText } from "@/components/ui/field";
import { Link } from "@/components/ui/link";
import { NumberField } from "@/components/ui/number-field";
import { Toaster, toast } from "@/components/ui/toast";

/** `sea` is how far away the water is, in metres. */
const PROGRAMME = [
  { time: "17:40", name: "The sand opens", text: "We walk out together from the boardwalk.", sea: 120, Shape: Steps },
  { time: "18:15", name: "Kelp Choir", text: "Forty voices, no microphones, and the wind if it wants to join.", sea: 260, Shape: Choir },
  { time: "19:20", name: "Tamsin Okoro", text: "Songs about her grandmother’s boat, for guitar and one loud foot.", sea: 410, Shape: Boat },
  { time: "20:24", name: "Solveig Aune Quartet", text: "Starts the minute the sea stands still.", sea: 480, Shape: Moon },
  { time: "21:40", name: "Mbeki and Lund", text: "Trumpet and tuba, walking towards each other from far away.", sea: 380, Shape: Duet },
  { time: "22:35", name: "Nattferge", text: "Slow dance music. The last song ends when your feet get wet.", sea: 210, Shape: Ferry },
];
const FARTHEST = 480;

const FACTS = [
  ["On your feet", "Boots or nothing at all. The sand is wet the whole evening."],
  ["Getting here", "Take the train to Fjærevik and walk for twelve minutes. The last train home leaves at 23:52."],
  ["If it rains", "We play. If the wind is too strong, we move to the Rope Works and write to you before noon."],
  ["Wheels", "A firm mat, one and a half metres wide, runs from the boardwalk to the front of the stage."],
  ["Food", "Fish soup, flatbread and coffee, sold from two boats that are not going anywhere until midnight."],
];

const TICKETS = [
  { id: "standard", name: "Standard", text: "Stand, walk, or bring something to sit on.", price: 490 },
  { id: "under-20", name: "Under 20", text: "Bring something that shows your age.", price: 290 },
  { id: "boardwalk", name: "Boardwalk chair", text: "A chair, a blanket and dry feet. 19 left.", price: 740 },
];

const QUESTIONS = [
  ["Is it safe?", "Yes. The water needs three hours to come back, and it comes slowly. Eight people from the rescue service are with us, and everyone is off the sand by 23:10."],
  ["Can I come later, or leave early?", "Yes. The gate at the boardwalk is open all evening, and your ticket lets you in more than once."],
  ["Can I bring my dog?", "Yes, on a lead. Think about its ears: stand at the back."],
  ["Can I get my money back?", "Until 8 May you can return a ticket yourself, from the link in your email. After that you can give it to someone else."],
];

const number = (value: number) => value.toLocaleString("en-GB");

export default function Website() {
  return (
    <div className="@container min-h-svh bg-background text-foreground">
      <header className="mx-auto flex max-w-wide items-center gap-stack-lg px-gutter py-inset-cell">
        <p className="me-auto text-heading-sm">Harbour Events</p>
        <nav aria-label="On this page" className="hidden gap-stack-lg @3xl:flex">
          <Link href="#programme" variant="standalone" className="text-foreground">
            Programme
          </Link>
          <Link href="#good-to-know" variant="standalone" className="text-foreground">
            Good to know
          </Link>
        </nav>
        <ButtonLink href="#tickets" size="sm">
          Choose tickets
        </ButtonLink>
      </header>
      <main>
        <Hero />
        <Programme />
        <GoodToKnow />
        <Tickets />
        <Questions />
      </main>
      <footer className="border-border border-t-thin">
        <div className="mx-auto flex max-w-wide flex-wrap items-center gap-x-stack-lg gap-y-stack-sm px-gutter py-stack-lg text-body-sm text-muted-foreground">
          <p className="me-auto">Harbour Events arranges Low Tide every spring.</p>
          <Link href="mailto:hello@harbour.example">hello@harbour.example</Link>
          <Link href="#privacy">Privacy</Link>
        </div>
      </footer>
      <Toaster />
    </div>
  );
}

/** One whole tide, from high water at 14:11 to high water at 02:37, as a shape in a box of 1 by 1. */
const SURFACE = Array.from({ length: 121 }, (_, i) => {
  const x = i / 120;
  const level = 0.5 + 0.5 * Math.cos(2 * Math.PI * x);
  return `${x.toFixed(4)} ${(0.7 - 0.6 * level).toFixed(4)}`;
});
const WATER = `M${SURFACE.join("L")}L1 1L0 1Z`;

/** The words are there twice, dry and under water, and the water decides which ones you see. */
function Hero() {
  const water = useId();
  return (
    <section aria-labelledby={`${water}-title`} className="relative isolate h-[calc(100svh-var(--spacing)*14)] max-h-240 min-h-136 overflow-hidden">
      <HeroWords
        title={
          <h1 id={`${water}-title`} className="text-display-lg">
            Low Tide
          </h1>
        }
      />
      <svg aria-hidden className="absolute size-0">
        <clipPath id={water} clipPathUnits="objectBoundingBox">
          <path d={WATER} />
        </clipPath>
      </svg>
      <div aria-hidden className="absolute inset-0 bg-primary text-primary-foreground" style={{ clipPath: `url(#${water})` }}>
        <HeroWords title={<p className="text-display-lg">Low Tide</p>} />
      </div>
    </section>
  );
}

function HeroWords({ title }: { title: ReactNode }) {
  return (
    <div className="mx-auto flex h-full max-w-wide flex-col px-gutter pt-[calc(31svh-var(--spacing)*6)] text-center @3xl:pt-[calc(38svh-var(--spacing)*8)]">
      {title}
      <div className="mt-auto grid grid-cols-2 items-end gap-x-gutter gap-y-stack-lg pb-gutter @3xl:grid-cols-3">
        <p className="col-span-2 mx-auto max-w-sm text-balance text-body-lg @3xl:order-1 @3xl:col-span-1">
          A concert on the sea floor. We follow the water out, play while it is gone, and walk home when it turns.
        </p>
        <p className="text-start text-heading-sm @3xl:text-title-lg">
          Saturday 22 May
          <br />
          17:40 to 23:10
        </p>
        <p className="text-end text-heading-sm @3xl:order-2 @3xl:text-title-lg">
          Fjærevik Sands
          <br />
          From 290 kr
        </p>
      </div>
    </div>
  );
}

function Programme() {
  return (
    <section id="programme" aria-labelledby="programme-title" className="-mt-px bg-primary text-primary-foreground">
      <div className="mx-auto max-w-wide px-gutter pt-section pb-section">
        <div className="mb-12 grid gap-x-12 gap-y-stack-md @4xl:grid-cols-2">
          <h2 id="programme-title" className="max-w-[12ch] text-display-md">
            The sea sets the programme
          </h2>
          <p className="max-w-reading self-end text-pretty text-body-lg">
            Low tide is at 20:24. The line beside each act shows how far out the water is when they start.
          </p>
        </div>
        <ol>
          {PROGRAMME.map(({ time, name, text, sea, Shape }) => (
            <li
              key={time}
              className="grid grid-cols-[auto_1fr] items-center gap-x-gutter gap-y-stack-md border-primary-foreground border-t-thin py-stack-lg @4xl:grid-cols-2 @4xl:gap-x-12"
            >
              <div className="contents @4xl:flex @4xl:items-center @4xl:gap-stack-lg">
                <svg aria-hidden viewBox="0 0 48 48" className="size-16 shrink-0 fill-current stroke-current @4xl:size-20">
                  <Shape />
                </svg>
                <div>
                  <p className="text-title-md tabular-nums">
                    <time>{time}</time>
                  </p>
                  <h3 className="text-title-lg">{name}</h3>
                </div>
              </div>
              <div className="col-span-2 flex flex-col gap-inline-md @4xl:col-span-1">
                <p className="max-w-reading text-pretty text-body-lg">{text}</p>
                <div className="flex items-center gap-inline-md text-label-md tabular-nums">
                  <span aria-hidden className="border-current border-t-thick" style={{ width: `${(sea / FARTHEST) * 75}%` }} />
                  <span className="shrink-0">
                    {sea} m<span className="sr-only"> to the water</span>
                  </span>
                </div>
              </div>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}

/** Pictures of the acts, made of a few flat shapes. */
function Steps() {
  return <path d="M0 48V36H12V24H24V12H36V0H48V48Z" stroke="none" />;
}
function Choir() {
  return [6, 18, 30, 42].map((x, i) => (
    <path key={x} d={`M${x - 5} 48V${12 + (i % 2) * 10}a5 5 0 0 1 10 0V48Z`} stroke="none" />
  ));
}
function Boat() {
  return <path d="M22 0V28H2ZM26 8V28H42ZM0 33H48L38 48H10Z" stroke="none" />;
}
function Moon() {
  return (
    <>
      <circle cx="24" cy="24" r="24" stroke="none" />
      <path d="M0 24H48M4 31H44M10 38H38" className="stroke-primary" strokeWidth="2.5" />
    </>
  );
}
function Duet() {
  return <path d="M0 6L22 24L0 42ZM48 6V42L26 24Z" stroke="none" />;
}
function Ferry() {
  return <path d="M0 34H48L42 48H6ZM8 20H40V30H8ZM16 8H24V16H16ZM28 8H36V16H28Z" stroke="none" />;
}

function GoodToKnow() {
  return (
    <section id="good-to-know" aria-labelledby="good-to-know-title" className="mx-auto max-w-wide px-gutter py-section">
      <div className="grid gap-x-12 gap-y-stack-lg @4xl:grid-cols-2">
        <div className="flex flex-col gap-stack-lg">
          <h2 id="good-to-know-title" className="text-display-md">
            Good to know
          </h2>
          <BeachMap />
        </div>
        <dl className="@4xl:pt-2">
          {FACTS.map(([name, text]) => (
            <div key={name} className="flex flex-col gap-stack-sm border-border border-b-thin py-stack-lg first:pt-0 last:border-b-0">
              <dt className="text-title-md">{name}</dt>
              <dd className="max-w-reading text-pretty text-body-lg text-muted-foreground">{text}</dd>
            </div>
          ))}
        </dl>
      </div>
    </section>
  );
}

function BeachMap() {
  return (
    <div
      role="img"
      dir="ltr"
      aria-label="Map. From the station, walk straight ahead to the boardwalk, and on to the stage, 300 metres out on the sand. The sea is behind the stage."
      className="relative min-h-80 flex-1 overflow-hidden rounded-card bg-muted text-label-md"
    >
      <svg aria-hidden viewBox="0 0 100 100" preserveAspectRatio="none" className="absolute inset-0 size-full fill-none">
        <path d="M0 0H100V20C80 34 66 16 44 24C26 30 14 22 0 30Z" className="fill-primary" />
        <path d="M0 82C22 72 40 86 62 78C78 72 90 78 100 72V100H0Z" className="fill-accent-pressed" />
        <path d="M50 92V46" className="stroke-foreground" strokeWidth="2" strokeDasharray="6 5" vectorEffect="non-scaling-stroke" />
      </svg>
      <span className="absolute start-gutter top-inset-md text-primary-foreground">The sea at 20:24</span>
      <Place top="46%">Stage</Place>
      <Place top="78%">Boardwalk</Place>
      <Place top="92%">Station</Place>
    </div>
  );
}

function Place({ top, children }: { top: string; children: ReactNode }) {
  return (
    <span className="absolute start-1/2 flex -translate-x-2 -translate-y-1/2 items-center gap-3" style={{ top }}>
      <span className="size-4 rounded-full border border-thick border-foreground bg-background" />
      {children}
    </span>
  );
}

function Tickets() {
  const [counts, setCounts] = useState<Record<string, number>>({ standard: 2 });
  const count = Object.values(counts).reduce((sum, n) => sum + n, 0);
  const total = TICKETS.reduce((sum, ticket) => sum + ticket.price * (counts[ticket.id] ?? 0), 0);
  const tickets = `${count} ${count === 1 ? "ticket" : "tickets"}`;
  return (
    <section id="tickets" aria-labelledby="tickets-title" className="bg-primary text-primary-foreground">
      <div className="mx-auto grid max-w-wide gap-x-12 gap-y-stack-lg px-gutter py-section @4xl:grid-cols-2">
        <div>
          <h2 id="tickets-title" className="text-display-lg">
            Tickets
          </h2>
          <p className="mt-stack-md max-w-reading text-pretty text-body-lg">You get them by email, one for each person. No account needed.</p>
        </div>
        <Card>
          <CardContent className="flex flex-col">
            {TICKETS.map(({ id, name, text, price }) => (
              <Field
                key={id}
                orientation="horizontal"
                className="flex-wrap items-center border-border border-b-thin py-stack-md first:pt-0"
              >
                <FieldText className="min-w-40">
                  <FieldLabel className="text-label-lg">{name}</FieldLabel>
                  <FieldDescription>{text}</FieldDescription>
                </FieldText>
                <p className="text-label-lg tabular-nums">{price} kr</p>
                <NumberField
                  className="w-36"
                  value={counts[id] ?? 0}
                  onValueChange={(next) => setCounts({ ...counts, [id]: next ?? 0 })}
                  min={0}
                  max={10}
                />
              </Field>
            ))}
          </CardContent>
          <CardFooter className="justify-between">
            <p>{count === 0 ? "Choose how many tickets you want." : "The price includes everything."}</p>
            <Button
              size="lg"
              disabled={count === 0}
              onClick={() => toast({ status: "success", title: `${tickets} held for you`, description: "Pay within ten minutes to keep them." })}
            >
              {count === 0 ? "Buy tickets" : `Buy ${tickets} for ${number(total)} kr`}
            </Button>
          </CardFooter>
        </Card>
      </div>
    </section>
  );
}

function Questions() {
  return (
    <section aria-labelledby="questions-title" className="mx-auto grid max-w-wide gap-x-12 gap-y-stack-lg px-gutter py-section @4xl:grid-cols-2">
      <h2 id="questions-title" className="text-title-lg">
        Questions people ask
      </h2>
      <Accordion defaultValue={["Is it safe?"]}>
        {QUESTIONS.map(([question, answer]) => (
          <AccordionItem key={question} value={question}>
            <AccordionTrigger className="text-label-lg">{question}</AccordionTrigger>
            <AccordionPanel className="text-body-md">{answer}</AccordionPanel>
          </AccordionItem>
        ))}
      </Accordion>
    </section>
  );
}
