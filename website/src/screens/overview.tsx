"use client";

import { Ellipsis, Mail, Search } from "lucide-react";
import { useState } from "react";
import { cn } from "@/lib/trueline";
import { Avatar, AvatarCount, AvatarGroup } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Callout, CalloutDescription, CalloutTitle } from "@/components/ui/callout";
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Field, FieldDescription, FieldLabel, FieldText } from "@/components/ui/field";
import { Input, InputGroup, InputIcon } from "@/components/ui/input";
import { Link } from "@/components/ui/link";
import { Menu, MenuContent, MenuDangerItem, MenuItem, MenuSeparator, MenuTrigger } from "@/components/ui/menu";
import { NumberField } from "@/components/ui/number-field";
import { Progress } from "@/components/ui/progress";
import { RadioCard, RadioGroup } from "@/components/ui/radio-group";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { Toaster, toast } from "@/components/ui/toast";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";

const number = (value: number) => value.toLocaleString("en-GB");

/** One evening in one picture: selling it, choosing a chair, and letting people in. */
export default function Overview() {
  return (
    <div className="@container min-h-svh bg-background text-foreground">
      <main className="mx-auto grid max-w-wide gap-4 p-4 @3xl:grid-cols-12 @3xl:p-gutter">
        <div className="flex flex-col gap-4 @3xl:col-span-6 @6xl:col-span-5">
          <Poster />
          <Sales />
        </div>
        <div className="flex flex-col gap-4 @3xl:col-span-6 @6xl:col-span-4">
          <Chairs />
          <Delivery />
        </div>
        <div className="grid gap-4 @3xl:col-span-12 @3xl:@max-6xl:grid-cols-2 @6xl:col-span-3 @6xl:grid-rows-[auto_1fr]">
          <Door />
          <Guests />
        </div>
      </main>
      <Toaster />
    </div>
  );
}

/** Lines that sag under a weight, less and less the deeper they are. */
const LINES = Array.from({ length: 15 }, (_, i) => {
  const sag = 95 * (1 - i / 15);
  return Array.from({ length: 81 }, (_, step) => {
    const x = step * 5;
    return `${step ? "L" : "M"}${x} ${(60 + i * 15 + sag * Math.exp(-(((x - 250) / 100) ** 2))).toFixed(1)}`;
  }).join("");
}).join("");

function Poster() {
  const [count, setCount] = useState<number | null>(2);
  const tickets = count ?? 0;
  return (
    <Card className="flex-1 gap-0 overflow-hidden py-0">
      <div className="flex flex-1 flex-col justify-between bg-primary text-primary-foreground">
        <div className="flex flex-wrap items-start justify-between gap-gutter p-inset-card">
          <h1 className="text-display-lg">
            Low
            <br />
            Tide
          </h1>
          <p className="text-body-md">
            Saturday 22 May
            <br />
            17:40 to 23:10
            <br />
            Fjærevik Sands
          </p>
        </div>
        {/* The moon pulls the water, and here it is heavy enough to lie in it. */}
        <svg aria-hidden viewBox="0 0 400 285" className="w-full fill-none">
          <path d={LINES} className="stroke-primary-foreground" strokeWidth="2" />
          <circle cx="250" cy="106" r="48" className="fill-primary-foreground" />
        </svg>
      </div>
      <Field orientation="horizontal" className="flex-wrap items-center p-inset-card">
        <FieldLabel className="self-center">Tickets</FieldLabel>
        <NumberField className="w-36" value={count} onValueChange={setCount} min={1} max={10} />
        <Button
          className="ms-auto @max-md:flex-1"
          disabled={tickets === 0}
          onClick={() => toast({ status: "success", title: "Tickets held for you", description: "Pay within ten minutes to keep them." })}
        >
          Buy for {number(tickets * 490)} kr
        </Button>
      </Field>
    </Card>
  );
}

const WEEK = [
  { day: "Mon", tickets: 12, kroner: 5880 },
  { day: "Tue", tickets: 11, kroner: 4990 },
  { day: "Wed", tickets: 14, kroner: 6460 },
  { day: "Thu", tickets: 17, kroner: 7930 },
  { day: "Fri", tickets: 24, kroner: 12010 },
  { day: "Sat", tickets: 31, kroner: 15940 },
  { day: "Sun", tickets: 21, kroner: 9890 },
];

function Sales() {
  const [unit, setUnit] = useState<"tickets" | "kroner">("tickets");
  const most = Math.max(...WEEK.map((day) => day[unit]));
  const total = WEEK.reduce((sum, day) => sum + day[unit], 0);
  return (
    <Card>
      <CardHeader>
        <CardTitle render={<h2 />}>{unit === "tickets" ? `${total} tickets last week` : `${number(total)} kr last week`}</CardTitle>
        <CardAction>
          <ToggleGroup
            variant="segmented"
            size="sm"
            aria-label="Count in"
            value={[unit]}
            onValueChange={([next]) => setUnit(next as typeof unit)}
          >
            <ToggleGroupItem value="tickets">Tickets</ToggleGroupItem>
            <ToggleGroupItem value="kroner">Kroner</ToggleGroupItem>
          </ToggleGroup>
        </CardAction>
      </CardHeader>
      <CardContent>
        <ol className="grid grid-cols-7 gap-1">
          {WEEK.map((day) => (
            <li key={day.day} className="flex flex-col gap-1 text-center text-caption-md text-muted-foreground tabular-nums">
              <span className="flex h-28 flex-col justify-end gap-1">
                <span className={cn("order-first", day[unit] === most && "font-medium text-foreground")}>
                  {unit === "tickets" ? day.tickets : `${(day.kroner / 1000).toFixed(1)}k`}
                </span>
                <span aria-hidden className="rounded-t-sm bg-chart-1" style={{ height: `${(day[unit] / most) * 80}%` }} />
              </span>
              {day.day}
            </li>
          ))}
        </ol>
      </CardContent>
    </Card>
  );
}

const ROWS = ["A", "B", "C", "D", "E", "F"];
const SEATS = ROWS.flatMap((row) => Array.from({ length: 8 }, (_, i) => `${row}${i + 1}`));
const TAKEN = new Set(["A1", "A2", "A3", "A4", "A5", "A6", "A7", "B2", "B3", "B4", "B5", "B6", "C1", "C2", "C7", "C8", "D5", "D6", "E3", "E4", "F8"]);

function Chairs() {
  const [chosen, setChosen] = useState(["C4", "C5"]);
  return (
    <Card>
      <CardHeader>
        <CardTitle render={<h2 />}>Chairs on the boardwalk</CardTitle>
        <CardDescription>Row A is closest to the stage.</CardDescription>
      </CardHeader>
      <CardContent>
        <ToggleGroup multiple aria-label="Chairs" value={chosen} onValueChange={setChosen} className="grid h-auto w-full grid-cols-8 gap-1">
          {SEATS.map((seat) => (
            <ToggleGroupItem
              key={seat}
              value={seat}
              disabled={TAKEN.has(seat)}
              aria-label={TAKEN.has(seat) ? `${seat}, taken` : undefined}
              className="aspect-square min-w-0 border-ghost-border bg-selected px-0 text-label-sm text-selected-foreground tabular-nums data-disabled:bg-muted data-disabled:text-muted-foreground data-pressed:bg-primary data-pressed:text-primary-foreground pointer-coarse:min-h-0"
            >
              {seat}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </CardContent>
      <CardFooter className="justify-between">
        <p role="status">
          {chosen.length === 0
            ? "Choose one or more chairs."
            : `${[...chosen].sort().join(", ")} for ${number(chosen.length * 740)} kr`}
        </p>
        <Button
          variant="secondary"
          size="sm"
          disabled={chosen.length === 0}
          onClick={() => toast({ title: `${chosen.length} ${chosen.length === 1 ? "chair" : "chairs"} held for ten minutes` })}
        >
          Hold the chairs
        </Button>
      </CardFooter>
    </Card>
  );
}

const LANGUAGES = [
  { value: "en", label: "English" },
  { value: "nb", label: "Norwegian" },
  { value: "pl", label: "Polish" },
];

function Delivery() {
  return (
    <Card className="flex-1">
      <CardHeader>
        <CardTitle render={<h2 />}>How do you want your tickets?</CardTitle>
      </CardHeader>
      <CardContent className="flex flex-1 flex-col gap-stack-md">
        <Field>
          <RadioGroup defaultValue="email" aria-label="How do you want your tickets?" className="grid py-0 @sm:grid-cols-2">
            <RadioCard value="email">
              <FieldLabel>By email</FieldLabel>
              <FieldDescription>At once</FieldDescription>
            </RadioCard>
            <RadioCard value="paper">
              <FieldLabel>On paper</FieldLabel>
              <FieldDescription>In four days</FieldDescription>
            </RadioCard>
          </RadioGroup>
        </Field>
        <Field>
          <FieldLabel>Email</FieldLabel>
          <InputGroup>
            <InputIcon>
              <Mail />
            </InputIcon>
            <Input type="email" defaultValue="leila.haddad@post.example" />
          </InputGroup>
        </Field>
        <Field>
          <FieldLabel>Language</FieldLabel>
          <Select items={LANGUAGES} defaultValue="en">
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {LANGUAGES.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field className="flex-1">
          <FieldLabel mark="Optional">Message to the crew</FieldLabel>
          <Textarea rows={2} className="flex-1" defaultValue="My father walks slowly. Can we come in ten minutes before the others?" />
        </Field>
        <Field orientation="horizontal">
          <Checkbox defaultChecked />
          <FieldLabel>Write to me if the weather changes the plan</FieldLabel>
        </Field>
      </CardContent>
      <CardFooter className="justify-end">
        <Button onClick={() => toast({ status: "success", title: "Your tickets are on their way" })}>Send the tickets</Button>
      </CardFooter>
    </Card>
  );
}

/** Always in the dark theme, because it is used outside at night. */
function Door() {
  return (
    <section aria-labelledby="door" className="dark flex flex-col gap-stack-lg rounded-card border border-thin border-border bg-background p-inset-card text-foreground">
      <div>
        <h2 id="door" className="text-heading-md">
          At the gate
        </h2>
        <p className="mt-stack-md text-display-md tabular-nums">214</p>
        <p className="text-body-sm text-muted-foreground">of 806 guests are on the sand</p>
      </div>
      <Progress value={214} max={806} label="Guests on the sand" labelHidden />
      <div className="flex items-center gap-inline-md">
        <Avatar aria-hidden name="Omar Haddad" />
        <p className="min-w-0 flex-1 text-label-md">
          Omar Haddad
          <br />
          <span className="text-body-sm text-muted-foreground">Row C, chair 5</span>
        </p>
        <Badge status="success">Inside</Badge>
      </div>
      <Field orientation="horizontal" className="mt-auto border-border border-t-thin pt-stack-md">
        <FieldText>
          <FieldLabel>Sound when a ticket is read</FieldLabel>
        </FieldText>
        <Switch defaultChecked />
      </Field>
      <Field>
        <Slider defaultValue={60} format={{ style: "unit", unit: "percent" }}>
          <FieldLabel>Lights on the boardwalk</FieldLabel>
        </Slider>
      </Field>
    </section>
  );
}

const GUESTS = [
  { name: "Grace Adeyemi", detail: "3 tickets", inside: false },
  { name: "Mateusz Nowak", detail: "4 tickets", inside: false },
  { name: "Pham Thi Minh", detail: "3 tickets", inside: false },
  { name: "Oskar Lie", detail: "1 ticket", inside: false },
  { name: "Sanna Virtanen", detail: "2 tickets", inside: false },
  { name: "Omar Haddad", detail: "Came in at 17:52", inside: true },
  { name: "Leila Haddad", detail: "Came in at 17:52", inside: true },
  { name: "Joana Pires", detail: "Came in at 17:49", inside: true },
];

function Guests() {
  return (
    <Card>
      <CardHeader>
        <CardTitle render={<h2 />}>Guests</CardTitle>
        <CardAction>
          <AvatarGroup aria-label="People at the gate" className="*:border-card">
            <Avatar size="sm" name="Ngozi Eze" />
            <Avatar size="sm" name="Tomasz Wilk" />
            <AvatarCount size="sm" count={3} label="3 more people at the gate" />
          </AvatarGroup>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-1 flex-col gap-stack-md">
        <Field>
          <InputGroup size="sm">
            <InputIcon>
              <Search />
            </InputIcon>
            <Input aria-label="Search for a guest" type="search" placeholder="Search for a guest" />
          </InputGroup>
        </Field>
        <Tabs defaultValue="waiting" className="flex-1">
          <TabsList aria-label="Guests">
            <TabsTab value="waiting">Waiting</TabsTab>
            <TabsTab value="inside">Inside</TabsTab>
          </TabsList>
          {["waiting", "inside"].map((tab) => (
            <TabsPanel key={tab} value={tab}>
              <ul className="flex flex-col gap-stack-md">
                {GUESTS.filter((guest) => guest.inside === (tab === "inside")).map(({ name, detail }) => (
                  <li key={name} className="flex items-center gap-inline-sm">
                    <p className="min-w-0 flex-1">
                      <span className="block truncate font-medium">{name}</span>
                      <span className="text-muted-foreground">{detail}</span>
                    </p>
                    <Menu>
                      <MenuTrigger render={<Button variant="ghost" size="sm" iconOnly aria-label={`Actions for ${name}`} />}>
                        <Ellipsis aria-hidden />
                      </MenuTrigger>
                      <MenuContent align="end">
                        <MenuItem onClick={() => toast({ status: "success", title: `Tickets sent to ${name} again` })}>
                          Send the tickets again
                        </MenuItem>
                        <MenuSeparator />
                        <MenuDangerItem onClick={() => toast({ title: `${name}’s order is cancelled` })}>Cancel the order</MenuDangerItem>
                      </MenuContent>
                    </Menu>
                  </li>
                ))}
              </ul>
            </TabsPanel>
          ))}
        </Tabs>
        <Callout status="warning" className="mt-auto">
          <CalloutTitle>The water turns at 20:24</CalloutTitle>
          <CalloutDescription>
            Close the gate at 22:30. <Link href="#plan" className="text-current">See the plan</Link>
          </CalloutDescription>
        </Callout>
      </CardContent>
    </Card>
  );
}
