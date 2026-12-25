"use client";

import { Plus, Trash2 } from "lucide-react";
import { type FormEvent, type ReactNode, useId, useRef, useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Avatar } from "@/components/ui/avatar";
import { Breadcrumb, BreadcrumbItem, BreadcrumbLink, BreadcrumbPage } from "@/components/ui/breadcrumb";
import { Button } from "@/components/ui/button";
import { Callout, CalloutActions, CalloutDescription, CalloutTitle } from "@/components/ui/callout";
import {
  Combobox,
  ComboboxChip,
  ComboboxChips,
  ComboboxContent,
  ComboboxInput,
  ComboboxItem,
} from "@/components/ui/combobox";
import { Field, FieldDescription, FieldError, FieldLabel, FieldText } from "@/components/ui/field";
import { Input, InputGroup, InputUnit } from "@/components/ui/input";
import { Link } from "@/components/ui/link";
import { NumberField } from "@/components/ui/number-field";
import { RadioCard, RadioGroup } from "@/components/ui/radio-group";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { Toaster, toast } from "@/components/ui/toast";

const SECTIONS = [
  ["event", "The event"],
  ["tickets", "Tickets"],
  ["visibility", "Who can see it"],
  ["messages", "Messages to you"],
  ["team", "Team"],
  ["cancel", "Cancel the event"],
] as const;

type Option = { value: string; label: string };
const VENUES: Option[] = [
  { value: "sands", label: "Fjærevik Sands" },
  { value: "rope-works", label: "The Rope Works, main hall" },
  { value: "rope-loft", label: "The Rope Works, loft" },
  { value: "boathouse", label: "Old Boathouse" },
  { value: "chapel", label: "Seamen’s Chapel" },
];
const CLOSES: Option[] = [
  { value: "start", label: "When the event starts" },
  { value: "hour", label: "One hour before it starts" },
  { value: "day", label: "The day before, at 18:00" },
];
const ROLES: Option[] = [
  { value: "owner", label: "Can do everything" },
  { value: "editor", label: "Can edit" },
  { value: "door", label: "Can check in guests" },
];
const TEAM = [
  { name: "Ada Berg", email: "ada@harbour.example", role: "owner" },
  { name: "Tomasz Wilk", email: "tomasz@harbour.example", role: "editor" },
  { name: "Ngozi Eze", email: "ngozi@harbour.example", role: "door" },
];
const COLLEAGUES: Option[] = [
  { value: "1", label: "Bilal Khan" },
  { value: "2", label: "Frida Moen" },
  { value: "3", label: "Joana Pires" },
  { value: "4", label: "Sander Vik" },
];
const MESSAGES = [
  { name: "A ticket type is almost sold out", text: "When one in ten is left.", on: true },
  { name: "A payment fails", text: "At once, with the name and phone number of the guest.", on: true },
  { name: "Sales of the day", text: "Every evening at 20:00.", on: false },
];

type TicketType = { id: number; name: string; price: number; count: number | null };
const TICKETS: TicketType[] = [
  { id: 1, name: "Standard", price: 490, count: 850 },
  { id: 2, name: "Under 20", price: 290, count: 250 },
  { id: 3, name: "Boardwalk chair", price: 740, count: 150 },
];

const number = (value: number) => value.toLocaleString("en-GB");

export default function Settings() {
  // A new key puts every field back to what was saved.
  const [version, setVersion] = useState(0);
  return (
    <div className="@container min-h-svh bg-background text-foreground">
      <main className="mx-auto flex max-w-content flex-col px-gutter pt-stack-lg">
        <Breadcrumb>
          <BreadcrumbItem>
            <BreadcrumbLink href="#events">Events</BreadcrumbLink>
          </BreadcrumbItem>
          <BreadcrumbItem>
            <BreadcrumbLink href="#low-tide">Low Tide</BreadcrumbLink>
          </BreadcrumbItem>
          <BreadcrumbItem>
            <BreadcrumbPage>Settings</BreadcrumbPage>
          </BreadcrumbItem>
        </Breadcrumb>
        <h1 className="mt-stack-md mb-stack-lg text-display-md @4xl:mb-12">Settings</h1>
        <div className="grid grid-cols-1 gap-x-12 @4xl:grid-cols-4">
          <nav aria-label="On this page" className="hidden @4xl:block">
            <ul className="sticky top-0 flex flex-col items-start border-border border-t-thin pt-11">
              {SECTIONS.map(([id, name]) => (
                <li key={id}>
                  <Link href={`#${id}`} variant="standalone" className="py-1 text-foreground">
                    {name}
                  </Link>
                </li>
              ))}
            </ul>
          </nav>
          <EventForm key={version} onDiscard={() => setVersion(version + 1)} />
        </div>
      </main>
      <Toaster className="bottom-24 sm:bottom-24" />
    </div>
  );
}

function EventForm({ onDiscard }: { onDiscard: () => void }) {
  const form = useRef<HTMLFormElement>(null);
  const [capacity, setCapacity] = useState<number | null>(1200);
  const [tickets, setTickets] = useState(TICKETS);
  const total = tickets.reduce((sum, ticket) => sum + (ticket.count ?? 0), 0);
  const tooMany = capacity === null ? 0 : Math.max(0, total - capacity);

  const save = (event: FormEvent) => {
    event.preventDefault();
    if (tooMany) form.current?.querySelector<HTMLElement>("#tickets [aria-invalid=true]")?.focus();
    else toast({ status: "success", title: "Settings saved", description: "Guests see the changes now." });
  };

  return (
    <form ref={form} onSubmit={save} className="flex min-w-0 flex-col @4xl:col-span-3">
      <Section id="event">
        <Field>
          <FieldLabel>Name</FieldLabel>
          <Input name="name" defaultValue="Low Tide" required />
        </Field>
        <Field>
          <FieldLabel>Short description</FieldLabel>
          <Textarea
            name="description"
            rows={2}
            defaultValue="Five and a half hours of music on the sea floor, from when the water leaves until it comes back."
          />
          <FieldDescription>Shown in search results and when someone shares the page.</FieldDescription>
        </Field>
        <Field>
          <FieldLabel>Place</FieldLabel>
          <Combobox items={VENUES} defaultValue={VENUES[0]}>
            <ComboboxInput placeholder="Search for a place" />
            <ComboboxContent empty="No place with that name. Check the spelling.">
              {(venue: Option) => (
                <ComboboxItem key={venue.value} value={venue}>
                  {venue.label}
                </ComboboxItem>
              )}
            </ComboboxContent>
          </Combobox>
        </Field>
        <div className="grid gap-inline-md @sm:grid-cols-3">
          <Field>
            <FieldLabel>Date</FieldLabel>
            <Input name="date" type="date" defaultValue="2027-05-22" />
          </Field>
          <Field>
            <FieldLabel>Starts</FieldLabel>
            <Input name="starts" type="time" defaultValue="17:40" />
          </Field>
          <Field>
            <FieldLabel>Ends</FieldLabel>
            <Input name="ends" type="time" defaultValue="23:10" />
          </Field>
        </div>
        <Field className="@sm:max-w-52">
          <FieldLabel>Room for</FieldLabel>
          <NumberField value={capacity} onValueChange={setCapacity} min={10} step={10} />
          <FieldDescription>The most guests at one time.</FieldDescription>
        </Field>
      </Section>

      <Section id="tickets">
        <ul className="flex flex-col gap-stack-lg @md:gap-inline-md">
          {tickets.map((ticket, index) => (
            <TicketRow
              key={ticket.id}
              ticket={ticket}
              first={index === 0}
              invalid={tooMany > 0}
              onChange={(change) => setTickets(tickets.map((other) => (other === ticket ? { ...ticket, ...change } : other)))}
              onRemove={() => setTickets(tickets.filter((other) => other !== ticket))}
            />
          ))}
        </ul>
        <div className="flex flex-wrap items-center justify-between gap-inline-md">
          <Button
            variant="secondary"
            onClick={() => setTickets([...tickets, { id: Date.now(), name: "", price: 0, count: 0 }])}
          >
            <Plus aria-hidden /> Add a ticket type
          </Button>
          <p className="text-body-sm text-muted-foreground tabular-nums">
            {number(total)} tickets, room for {number(capacity ?? 0)}
          </p>
        </div>
        <div role="status">
          {tooMany > 0 && (
            <Callout status="danger">
              <CalloutTitle>
                There {tooMany === 1 ? "is 1 ticket" : `are ${number(tooMany)} tickets`} too many
              </CalloutTitle>
              <CalloutDescription>
                Your ticket types add up to {number(total)}, and there is room for {number(capacity ?? 0)}. Sell fewer tickets, or
                make more room under The event.
              </CalloutDescription>
              {(tickets[0]?.count ?? 0) > tooMany && (
                <CalloutActions>
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => setTickets(tickets.map((ticket, i) => (i ? ticket : { ...ticket, count: ticket.count! - tooMany })))}
                  >
                    Set {tickets[0]!.name || "the first type"} to {number(tickets[0]!.count! - tooMany)}
                  </Button>
                </CalloutActions>
              )}
            </Callout>
          )}
        </div>
        <Field>
          <FieldLabel>Sales close</FieldLabel>
          <Choice options={CLOSES} defaultValue="hour" className="@sm:max-w-72" />
        </Field>
      </Section>

      <Section id="visibility">
        <Field render={<fieldset />}>
          <legend className="sr-only">Who can see the event</legend>
          <RadioGroup defaultValue="everyone">
            <RadioCard value="everyone">
              <FieldLabel>Everyone</FieldLabel>
              <FieldDescription>Listed on your page, and people can find it by searching.</FieldDescription>
            </RadioCard>
            <RadioCard value="link">
              <FieldLabel>People with the link</FieldLabel>
              <FieldDescription>Not listed anywhere. Anyone who has the link can buy tickets.</FieldDescription>
            </RadioCard>
            <RadioCard value="invited">
              <FieldLabel>Invited guests</FieldLabel>
              <FieldDescription>Each guest gets a link of their own, which works once.</FieldDescription>
            </RadioCard>
          </RadioGroup>
        </Field>
      </Section>

      <Section id="messages">
        <div className="flex flex-col gap-stack-md">
          {MESSAGES.map(({ name, text, on }) => (
            <Field key={name} orientation="horizontal" className="border-border border-b-thin pb-stack-md">
              <FieldText>
                <FieldLabel>{name}</FieldLabel>
                <FieldDescription>{text}</FieldDescription>
              </FieldText>
              <Switch defaultChecked={on} />
            </Field>
          ))}
        </div>
        <Field>
          <FieldLabel mark="Optional">Phone number for urgent messages</FieldLabel>
          <InputGroup className="@sm:max-w-72">
            <InputUnit>+47</InputUnit>
            <Input name="phone" type="tel" autoComplete="tel-national" />
          </InputGroup>
        </Field>
      </Section>

      <Section id="team">
        <ul className="flex flex-col gap-stack-md">
          {TEAM.map(({ name, email, role }) => (
            <li key={email} className="flex flex-wrap items-center gap-inline-md">
              <Avatar aria-hidden name={name} />
              <div className="min-w-0 flex-1">
                <p className="text-label-md">{name}</p>
                <p className="truncate text-body-sm text-muted-foreground">{email}</p>
              </div>
              <Choice label={`What ${name} can do`} options={ROLES} defaultValue={role} disabled={role === "owner"} className="@sm:w-56" />
            </li>
          ))}
        </ul>
        <Invite />
      </Section>

      <Section id="cancel">
        <Cancel />
      </Section>

      {/* The scroll padding of the page keeps what gets focus out from under this bar. */}
      <div className="sticky bottom-0 z-sticky -mx-gutter flex flex-wrap items-center justify-end gap-inline-md border-border border-t-thin bg-background px-gutter py-inset-cell @4xl:mx-0 @4xl:px-0 [html:has(&)]:scroll-pb-20">
        <p className="me-auto text-body-sm">
          {tooMany > 0 ? (
            <>
              <Link href="#tickets">Fix the number of tickets</Link> before you save
            </>
          ) : (
            <span className="text-muted-foreground">Ready to save</span>
          )}
        </p>
        <Button variant="ghost" onClick={onDiscard}>
          Discard changes
        </Button>
        <Button type="submit">Save changes</Button>
      </div>
    </form>
  );
}

const ABOUT = {
  event: "What guests see first, on the page and on the ticket.",
  tickets: "Prices include VAT. Tickets that are already sold keep their price.",
  visibility: "You can change this at any time, also after sales have started.",
  messages: "We send them by email to everyone on the team who can edit.",
  team: "People who work with this event.",
  cancel: "Stops sales and pays everyone back.",
} satisfies Record<(typeof SECTIONS)[number][0], string>;

function Section({ id, children }: { id: (typeof SECTIONS)[number][0]; children: ReactNode }) {
  const name = SECTIONS.find((section) => section[0] === id)![1];
  return (
    <section id={id} aria-labelledby={`${id}-title`} className="grid scroll-mt-4 gap-x-12 gap-y-stack-lg border-border border-t-thin py-12 @4xl:grid-cols-3">
      <div>
        <h2 id={`${id}-title`} className="text-title-md">
          {name}
        </h2>
        <p className="mt-2 max-w-reading text-pretty text-body-sm text-muted-foreground">{ABOUT[id]}</p>
      </div>
      <div className="@container flex min-w-0 flex-col gap-gutter @4xl:col-span-2">{children}</div>
    </section>
  );
}

function TicketRow({
  ticket,
  first,
  invalid,
  onChange,
  onRemove,
}: {
  ticket: TicketType;
  first: boolean;
  invalid: boolean;
  onChange: (change: Partial<TicketType>) => void;
  onRemove: () => void;
}) {
  // The columns share the labels of the first row where there is room for columns.
  const label = first ? undefined : "@md:sr-only";
  return (
    <li className="grid grid-cols-12 items-end gap-inline-md">
      <Field className="col-span-10 @md:col-span-4">
        <FieldLabel className={label}>Ticket type</FieldLabel>
        <Input value={ticket.name} placeholder="Name of the ticket" onValueChange={(name) => onChange({ name })} />
      </Field>
      <Field className="col-span-6 @md:col-span-3">
        <FieldLabel className={label}>Price</FieldLabel>
        <InputGroup>
          <Input
            inputMode="numeric"
            value={ticket.price}
            onValueChange={(price) => onChange({ price: Number(price.replace(/\D/g, "")) })}
            className="tabular-nums"
          />
          <InputUnit>kr</InputUnit>
        </InputGroup>
      </Field>
      <Field invalid={invalid} className="col-span-6 @md:col-span-4">
        <FieldLabel className={label}>How many</FieldLabel>
        <NumberField value={ticket.count} onValueChange={(count) => onChange({ count })} min={0} step={10} />
      </Field>
      <Button
        variant="ghost"
        iconOnly
        aria-label={`Remove ${ticket.name || "this ticket type"}`}
        onClick={onRemove}
        className="justify-self-end @max-md:col-span-2 @max-md:col-start-11 @max-md:row-start-1"
      >
        <Trash2 aria-hidden />
      </Button>
    </li>
  );
}

function Choice({
  label,
  options,
  defaultValue,
  disabled,
  className,
}: {
  label?: string;
  options: Option[];
  defaultValue: string;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <Select items={options} defaultValue={defaultValue} disabled={disabled}>
      <SelectTrigger aria-label={label} className={className}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {options.map((option) => (
          <SelectItem key={option.value} value={option.value}>
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function Invite() {
  const [people, setPeople] = useState<Option[]>([]);
  const names = people.map((person) => person.label).join(", ");
  return (
    <Field>
      <FieldLabel>Add people</FieldLabel>
      <div className="flex flex-wrap items-start gap-inline-md">
        <Combobox items={COLLEAGUES} multiple value={people} onValueChange={setPeople}>
          <ComboboxChips placeholder="Search by name" className="min-w-48 flex-1">
            {(person: Option) => <ComboboxChip key={person.value}>{person.label}</ComboboxChip>}
          </ComboboxChips>
          <ComboboxContent empty="Nobody in Harbour Events has that name.">
            {(person: Option) => (
              <ComboboxItem key={person.value} value={person}>
                {person.label}
              </ComboboxItem>
            )}
          </ComboboxContent>
        </Combobox>
        <Button
          variant="secondary"
          disabled={people.length === 0}
          onClick={() => {
            toast({ status: "success", title: "Invitations sent", description: names });
            setPeople([]);
          }}
        >
          Send invitations
        </Button>
      </div>
    </Field>
  );
}

function Cancel() {
  const [typed, setTyped] = useState("");
  const id = useId();
  return (
    <div className="flex flex-col items-start gap-stack-md">
      <p className="text-pretty text-body-md">
        806 guests get an email and their money back, 395,090 kr in total. You cannot undo this. If you only need another day, change the
        date instead: the tickets stay valid.
      </p>
      <AlertDialog onOpenChange={() => setTyped("")}>
        <AlertDialogTrigger render={<Button variant="danger" />}>Cancel the event</AlertDialogTrigger>
        <AlertDialogContent>
          <AlertDialogTitle>Cancel Low Tide?</AlertDialogTitle>
          <AlertDialogDescription>
            We tell 806 guests and pay back 395,090 kr. The money leaves your account today.
          </AlertDialogDescription>
          <Field className="mt-stack-md">
            <FieldLabel htmlFor={id}>Write the name of the event to confirm</FieldLabel>
            <Input id={id} value={typed} onValueChange={setTyped} autoComplete="off" placeholder="Low Tide" />
            <FieldError match={typed !== "" && !"Low Tide".startsWith(typed)}>Write Low Tide, with a capital L and T.</FieldError>
          </Field>
          <AlertDialogFooter>
            <AlertDialogCancel>Keep the event</AlertDialogCancel>
            <AlertDialogAction
              disabled={typed !== "Low Tide"}
              onClick={() => toast({ title: "Low Tide is cancelled", description: "806 guests are getting an email." })}
            >
              Cancel the event
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
