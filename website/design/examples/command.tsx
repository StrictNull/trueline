import { CalendarDays, CalendarPlus, Settings, Ticket, User } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Command, CommandTrigger, type CommandGroup, type CommandProps } from "@/components/ui/command";

const go = (hash: string) => () => {
  location.hash = hash;
};

const groups: CommandGroup[] = [
  {
    label: "Actions",
    items: [
      { id: "new-event", label: "Add event", icon: <CalendarPlus aria-hidden />, keywords: ["new", "create"], onSelect: go("new-event") },
      { id: "settings", label: "Open settings", icon: <Settings aria-hidden />, keywords: ["preferences"], onSelect: go("settings") },
    ],
  },
  {
    label: "Events",
    items: [
      { id: "winter", label: "Winter concert", icon: <CalendarDays aria-hidden />, detail: "12 February", onSelect: go("winter-concert") },
      { id: "run", label: "Harbour run", icon: <CalendarDays aria-hidden />, detail: "3 May", onSelect: go("harbour-run") },
    ],
  },
  {
    label: "Guests",
    items: [
      { id: "ada", label: "Ada Berg", icon: <User aria-hidden />, detail: "2 tickets", onSelect: go("ada-berg") },
      { id: "ingrid", label: "Ingrid Solheim", icon: <User aria-hidden />, detail: "12 tickets", onSelect: go("ingrid-solheim") },
    ],
  },
];

/** Finds anything from anywhere. Press Ctrl and K, or Command and K on a Mac. */
export default function Example(props: Partial<CommandProps>) {
  return (
    <Command groups={groups} label="Search events, orders and guests" {...props}>
      <CommandTrigger>Search</CommandTrigger>
    </Command>
  );
}

/** Opened by a button of your own. Only one search on a page can have the shortcut, so this one has none. */
export function FromButton() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button variant="secondary" onClick={() => setOpen(true)}>
        <Ticket aria-hidden />
        Find an order
      </Button>
      <Command
        label="Find an order"
        shortcut={null}
        open={open}
        onOpenChange={setOpen}
        groups={[
          {
            label: "Latest orders",
            items: [
              { id: "1042", label: "1042, Ada Berg", detail: <Badge status="success">Paid</Badge>, onSelect: go("order-1042") },
              { id: "1041", label: "1041, Omar Haddad", detail: <Badge status="warning">Awaiting payment</Badge>, onSelect: go("order-1041") },
            ],
          },
        ]}
      />
    </>
  );
}
