import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogClose,
  DialogContent,
  type DialogContentProps,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";

/** A short task that belongs to the page behind it. Focus starts in the first field. */
export default function Example(props: DialogContentProps) {
  return (
    <Dialog>
      <DialogTrigger render={<Button variant="secondary" />}>Rename event</DialogTrigger>
      <DialogContent {...props}>
        <DialogHeader>
          <DialogTitle>Rename event</DialogTitle>
          <DialogDescription>Guests see the new name on their tickets right away.</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <Field>
            <FieldLabel>Event name</FieldLabel>
            <Input defaultValue="Summer festival" />
          </Field>
        </DialogBody>
        <DialogFooter>
          <DialogClose render={<Button variant="secondary" />}>Cancel</DialogClose>
          <DialogClose render={<Button />}>Save name</DialogClose>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Long content scrolls between the title and the buttons, which stay in view. */
export function LongContent() {
  return (
    <Dialog>
      <DialogTrigger render={<Button variant="secondary" />}>Read refund rules</DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Refund rules</DialogTitle>
          <DialogDescription>These apply to every ticket you sell.</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <div className="flex flex-col gap-stack-md text-body-sm">
            {rules.map(([title, text]) => (
              <section key={title} className="flex flex-col gap-1">
                <h3 className="text-label-md">{title}</h3>
                <p className="text-muted-foreground">{text}</p>
              </section>
            ))}
          </div>
        </DialogBody>
        <DialogFooter>
          <DialogClose render={<Button />}>Done</DialogClose>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Opened from code. It closes after the work is done, so a failure can be shown inside it. */
export function Controlled() {
  const [open, setOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant="secondary" />}>Add guest</DialogTrigger>
      <DialogContent>
        <form
          className="contents"
          onSubmit={(event) => {
            event.preventDefault();
            setSaving(true);
            setTimeout(() => {
              setSaving(false);
              setOpen(false);
            }, 1200);
          }}
        >
          <DialogHeader>
            <DialogTitle>Add guest</DialogTitle>
          </DialogHeader>
          <DialogBody>
            <div className="flex flex-col gap-stack-md">
              <Field>
                <FieldLabel>Full name</FieldLabel>
                <Input autoComplete="off" />
              </Field>
              <Field>
                <FieldLabel>Email</FieldLabel>
                <Input type="email" autoComplete="off" />
              </Field>
            </div>
          </DialogBody>
          <DialogFooter>
            <DialogClose render={<Button variant="secondary" />}>Cancel</DialogClose>
            <Button type="submit" loading={saving}>
              Add guest
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

const rules = [
  ["Until 14 days before", "The guest gets the full price back. The booking fee is not returned."],
  ["Between 14 and 2 days before", "The guest gets half of the price back, or a ticket for another date."],
  ["The last 2 days", "Tickets cannot be refunded, but the guest can give the ticket to someone else."],
  ["When you cancel the event", "Every guest gets everything back, the booking fee included. You do not have to do anything."],
  ["When you move the event", "Guests have 30 days to ask for their money back. After that the ticket is valid for the new date."],
  ["Group orders", "The person who placed the order decides for the whole group. Single tickets can be refunded too."],
  ["Gift cards", "The amount goes back to the same gift card. If it has expired, it is valid for another 6 months."],
  ["How long it takes", "Most banks show the money within 5 working days. Some cards take up to 10."],
];
