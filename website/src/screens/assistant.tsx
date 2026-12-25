"use client";

import { ArrowUp, CalendarDays, Check, Paperclip, Square, SquarePen } from "lucide-react";
import { type FormEvent, type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { cn } from "@/lib/trueline";
import { Accordion, AccordionItem, AccordionPanel, AccordionTrigger } from "@/components/ui/accordion";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Sheet, SheetBody, SheetContent, SheetHeader, SheetTitle, SheetTrigger } from "@/components/ui/sheet";
import { Spinner } from "@/components/ui/spinner";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { Textarea } from "@/components/ui/textarea";

const PLACES = [
  { name: "The Rope Works, main hall", room: 300, answer: "Free all day" },
  { name: "The Rope Works, loft", room: 80, answer: "Too small" },
  { name: "Old Boathouse", room: 220, answer: "Booked until 15:00" },
];

const letterFor = (doors: string) =>
  `It looks like rain on Saturday, so the Repair Fair moves indoors, to the main hall of the Rope Works. Doors open at ${doors}. Your ticket is still valid.`;

const ANSWER =
  "Eleven of the 23 menders wrote that they need power or a strong table, so I would give them the north side of the hall. There is a goods lift by the quay, and they can drive all the way up to it. If you want, I can ask them to come at 10:00 and send each of them the number of their table. The other twelve can come when the doors open.";

type Message = { from: "you" | "assistant"; text: string };
type Decision = "open" | "moved" | "kept";

export default function Assistant() {
  const [decision, setDecision] = useState<Decision>("open");
  const [doors, setDoors] = useState("11:30");
  const proposal = useRef<HTMLDivElement>(null);
  const [messages, setMessages] = useState<Message[]>([
    { from: "you", text: "And the people who do the repairs? Some of them bring heavy tools." },
    { from: "assistant", text: ANSWER },
  ]);
  const [words, setWords] = useState(17);
  const last = messages[messages.length - 1]!;
  const total = last.text.split(" ").length;
  const writing = words < total;

  useEffect(() => {
    if (!writing) return;
    const timer = setInterval(() => setWords((shown) => shown + 1), 160);
    return () => clearInterval(timer);
  }, [writing]);

  const sent = messages.length > 2;
  useEffect(() => {
    if (sent) scrollTo(0, document.documentElement.scrollHeight);
  }, [sent, messages.length]);
  useEffect(() => {
    const page = document.documentElement;
    // Follows the new text, but leaves people alone who have scrolled up to read.
    if (sent && page.scrollHeight - innerHeight - scrollY < 100) scrollTo(0, page.scrollHeight);
  }, [sent, words]);

  const decide = (next: Decision) => {
    setDecision(next);
    // The button that was pressed is gone, so focus moves to what took its place.
    proposal.current?.focus();
  };
  const stop = () => {
    setMessages([...messages.slice(0, -1), { ...last, text: last.text.split(" ").slice(0, words).join(" ") }]);
  };
  const send = (text: string) => {
    setMessages([
      ...messages,
      { from: "you", text },
      { from: "assistant", text: "This page is an example, so there is nobody here to answer you. In your own product, the reply would be written here, word by word." },
    ]);
    setWords(0);
  };

  const facts = <Facts moved={decision === "moved"} doors={doors} onUndo={() => decide("open")} />;

  return (
    <div className="@container bg-background text-foreground">
      <div className="flex min-h-svh flex-col">
        {/* The scroll padding of the page keeps what gets focus out from under the bars. */}
        <header className="sticky top-0 z-sticky flex items-center gap-inline-sm border-border border-b-thin bg-background p-2 ps-gutter [html:has(&)]:scroll-pt-16">
          <h1 className="min-w-0 flex-1 truncate text-heading-sm">Repair Fair</h1>
          <Sheet>
            <SheetTrigger render={<Button variant="ghost" className="@5xl:hidden" />}>
              <CalendarDays aria-hidden /> The event
            </SheetTrigger>
            <SheetContent>
              <SheetHeader>
                <SheetTitle>Repair Fair</SheetTitle>
              </SheetHeader>
              <SheetBody>{facts}</SheetBody>
            </SheetContent>
          </Sheet>
          <Button variant="ghost" iconOnly aria-label="Start a new conversation">
            <SquarePen aria-hidden />
          </Button>
        </header>

        <div className="flex flex-1">
          <main className="flex min-w-0 flex-1 flex-col px-gutter">
            <div
              role="log"
              aria-label="Conversation"
              aria-busy={writing}
              className="mx-auto flex w-full max-w-reading flex-1 flex-col gap-stack-lg py-stack-lg text-body-md"
            >
              <You>The forecast for the Repair Fair on Saturday looks bad. Can we move it indoors without losing anyone?</You>
              <Reply>
                <p>Yes. The main hall of the Rope Works is free, and it has room for all 142 guests and 23 menders. Nobody needs a new ticket.</p>
                <Work />
                <div ref={proposal} tabIndex={-1} className="scroll-m-24 rounded-card outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid">
                  <Proposal decision={decision} onDecide={decide} doors={doors} onDoorsChange={setDoors} />
                </div>
              </Reply>
              {messages.map((message, index) =>
                message.from === "you" ? (
                  <You key={index}>{message.text}</You>
                ) : (
                  <Reply key={index}>
                    {message === last && writing ? (
                      <p>
                        {message.text.split(" ").slice(0, words).join(" ")}{" "}
                        <Spinner size="sm" label="Still writing" className="align-middle" />
                      </p>
                    ) : (
                      <p>{message.text}</p>
                    )}
                  </Reply>
                ),
              )}
            </div>
            <Composer writing={writing} onStop={stop} onSend={send} />
          </main>
          <aside aria-labelledby="event" className="hidden w-88 shrink-0 border-border border-s-thin @5xl:block">
            <div className="sticky top-14 p-gutter">
              <h2 id="event" className="mb-stack-md text-title-md">
                Repair Fair
              </h2>
              {facts}
            </div>
          </aside>
        </div>
      </div>
    </div>
  );
}

function You({ children }: { children: ReactNode }) {
  return (
    <div className="ms-auto max-w-md rounded-card bg-muted px-inset-lg py-inset-cell">
      <span className="sr-only">You: </span>
      {children}
    </div>
  );
}

function Reply({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-col gap-stack-md text-pretty">
      <span className="sr-only">Assistant: </span>
      {children}
    </div>
  );
}

/** What the assistant did, in the past tense, with the facts it found. */
function Work() {
  return (
    <Accordion defaultValue={["places"]} className="border-border border-y-thin">
      <AccordionItem value="places">
        <Done>Asked three places about Saturday 24 April</Done>
        <AccordionPanel className="max-w-full">
          <Table caption="Places on Saturday 24 April" captionHidden>
            <TableHeader>
              <TableRow>
                <TableHead>Place</TableHead>
                <TableHead numeric>Room for</TableHead>
                <TableHead>Saturday</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {PLACES.map(({ name, room, answer }) => (
                <TableRow key={name}>
                  <TableCell>{name}</TableCell>
                  <TableCell numeric>{room}</TableCell>
                  <TableCell>{answer}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </AccordionPanel>
      </AccordionItem>
    </Accordion>
  );
}

function Done({ children }: { children: ReactNode }) {
  return (
    <AccordionTrigger headingLevel={2}>
      <span className="flex items-center gap-inline-md">
        <Check aria-hidden className="size-icon-md shrink-0 text-success" />
        {children}
      </span>
    </AccordionTrigger>
  );
}

type ProposalProps = {
  decision: Decision;
  onDecide: (decision: Decision) => void;
  doors: string;
  onDoorsChange: (doors: string) => void;
};

/** Nothing happens until the person says yes, and the button says what will happen. */
function Proposal({ decision, onDecide, doors, onDoorsChange }: ProposalProps) {
  const [editing, setEditing] = useState(false);
  // Follows the new time until the person writes something else.
  const [written, setWritten] = useState<string>();
  const letter = written ?? letterFor(doors);

  if (decision !== "open") {
    const moved = decision === "moved";
    return (
      <Card variant="sunken" role="status">
        <CardHeader>
          <CardTitle render={<h2 />}>{moved ? "The fair has moved" : "The fair stays outdoors"}</CardTitle>
          <CardDescription>
            {moved
              ? `The page and the tickets are changed, and 142 guests are getting your email. Doors open at ${doors}.`
              : "Nothing has changed, and nobody has been told anything."}
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Button variant="secondary" size="sm" onClick={() => onDecide("open")}>
            {moved ? "Move it back" : "Look at the proposal again"}
          </Button>
        </CardContent>
      </Card>
    );
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle render={<h2 />}>Move the fair to the Rope Works</CardTitle>
        <CardDescription>Nothing has changed yet. This is what I would do.</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-stack-md">
        <dl className="flex flex-col">
          <Change name="Place" from="Harbour Square" to="The Rope Works, main hall" />
          {!editing && <Change name="Doors open" from="11:00" to={doors} />}
        </dl>
        {editing ? (
          <>
            <Field className="max-w-40">
              <FieldLabel>Doors open</FieldLabel>
              <Input type="time" value={doors} onValueChange={onDoorsChange} />
            </Field>
            <Field>
              <FieldLabel>Email to 142 guests</FieldLabel>
              <Textarea value={letter} onChange={(event) => setWritten(event.target.value)} />
              <FieldDescription>The map to the Rope Works is added at the end.</FieldDescription>
            </Field>
          </>
        ) : (
          <div>
            <h3 className="text-label-md">Email to 142 guests</h3>
            <p className="mt-stack-sm text-muted-foreground">{letter}</p>
          </div>
        )}
      </CardContent>
      <CardFooter>
        <Button onClick={() => onDecide("moved")}>Move it and send the email</Button>
        <Button variant="secondary" onClick={() => setEditing(!editing)}>
          {editing ? "Done changing" : "Change it first"}
        </Button>
        <Button variant="ghost" onClick={() => onDecide("kept")}>
          Leave it outdoors
        </Button>
      </CardFooter>
    </Card>
  );
}

function Change({ name, from, to }: { name: string; from: string; to: string }) {
  return (
    <div className="grid grid-cols-3 gap-inline-md border-border border-t-thin py-inset-cell">
      <dt className="font-medium">{name}</dt>
      <dd className="col-span-2 flex flex-wrap gap-x-inline-md">
        <del className="text-muted-foreground">
          <span className="sr-only">Now: </span>
          {from}
        </del>
        <ins className="font-medium no-underline">
          <span className="sr-only">New: </span>
          {to}
        </ins>
      </dd>
    </div>
  );
}

/** The event as it is now, so people can see that the assistant did what it said. */
function Facts({ moved, doors, onUndo }: { moved: boolean; doors: string; onUndo: () => void }) {
  const facts = [
    ["Date", "Saturday 24 April 2027"],
    ["Place", moved ? "The Rope Works, main hall" : "Harbour Square"],
    ["Doors open", moved ? doors : "11:00"],
    ["Guests", "142"],
    ["Menders", "23"],
  ];
  return (
    <div className="flex flex-col gap-stack-lg text-body-sm">
      <dl>
        {facts.map(([name, value]) => (
          <div key={name} className="flex justify-between gap-inline-md border-border border-t-thin py-inset-cell">
            <dt className="text-muted-foreground">{name}</dt>
            <dd className="text-end font-medium tabular-nums">{value}</dd>
          </div>
        ))}
      </dl>
      <section>
        <h3 className="text-heading-sm">Changed in this conversation</h3>
        {moved ? (
          <div className="mt-stack-sm flex items-start justify-between gap-inline-md">
            <p className="text-muted-foreground">New place, new time, and an email to 142 guests.</p>
            <Button variant="secondary" size="sm" onClick={onUndo}>
              Undo
            </Button>
          </div>
        ) : (
          <p className="mt-stack-sm text-muted-foreground">Nothing yet. The assistant asks before it changes anything.</p>
        )}
      </section>
    </div>
  );
}

function Composer({ writing, onStop, onSend }: { writing: boolean; onStop: () => void; onSend: (text: string) => void }) {
  const [text, setText] = useState("");
  const submit = (event: FormEvent | KeyboardEvent) => {
    event.preventDefault();
    if (writing || !text.trim()) return;
    onSend(text.trim());
    setText("");
  };
  return (
    <div className="sticky bottom-0 z-sticky bg-background pb-stack-md [html:has(&)]:scroll-pb-40">
      <form
        onSubmit={submit}
        className={cn(
          "mx-auto flex w-full max-w-reading flex-col rounded-card border border-thin border-input bg-field p-2",
          "has-[textarea:focus-visible]:outline-focus has-[textarea:focus-visible]:outline-ring has-[textarea:focus-visible]:outline-solid",
        )}
      >
        <label htmlFor="message" className="sr-only">
          Message to the assistant
        </label>
        <Textarea
          id="message"
          rows={1}
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) submit(event);
          }}
          placeholder="Ask for a change, or ask a question"
          // The box around it shows the focus, together with the buttons.
          className="max-h-48 overflow-y-auto border-ghost-border px-2 text-body-md focus-visible:[box-shadow:none]! focus-visible:outline-none!"
        />
        <div className="flex items-center justify-between">
          <Button variant="ghost" size="sm" iconOnly aria-label="Add a file">
            <Paperclip aria-hidden />
          </Button>
          {writing ? (
            <Button size="sm" variant="secondary" onClick={onStop}>
              <Square aria-hidden className="fill-current" /> Stop writing
            </Button>
          ) : (
            <Button type="submit" size="sm" disabled={!text.trim()}>
              <ArrowUp aria-hidden /> Send
            </Button>
          )}
        </div>
      </form>
    </div>
  );
}
