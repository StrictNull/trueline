import { Button } from "@/components/ui/button";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import {
  Sheet,
  SheetBody,
  SheetClose,
  SheetContent,
  type SheetContentProps,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";

/** Details or a longer form beside the list it came from. */
export default function Example(props: SheetContentProps) {
  return (
    <Sheet>
      <SheetTrigger render={<Button variant="secondary" />}>Edit ticket type</SheetTrigger>
      <SheetContent {...props}>
        <SheetHeader>
          <SheetTitle>Edit ticket type</SheetTitle>
          <SheetDescription>Changes apply to tickets sold from now on.</SheetDescription>
        </SheetHeader>
        <SheetBody>
          <div className="flex flex-col gap-stack-md">
            <Field>
              <FieldLabel>Name</FieldLabel>
              <Input defaultValue="Early bird" />
            </Field>
            <Field>
              <FieldLabel>Price</FieldLabel>
              <Input defaultValue="450" inputMode="numeric" />
              <FieldDescription>In kroner, with the booking fee included.</FieldDescription>
            </Field>
          </div>
        </SheetBody>
        <SheetFooter>
          <SheetClose render={<Button variant="secondary" />}>Cancel</SheetClose>
          <SheetClose render={<Button />}>Save ticket type</SheetClose>
        </SheetFooter>
      </SheetContent>
    </Sheet>
  );
}

/** Start and end follow the reading direction. Top and bottom suit short content on a phone. */
export function Sides() {
  return (
    <div className="flex flex-wrap gap-inline-md">
      {(["start", "end", "top", "bottom"] as const).map((side) => (
        <Sheet key={side}>
          <SheetTrigger render={<Button variant="secondary" />}>From {side}</SheetTrigger>
          <SheetContent side={side}>
            <SheetHeader>
              <SheetTitle>Order 1042</SheetTitle>
              <SheetDescription>Placed by Ingrid Solberg on 12 May.</SheetDescription>
            </SheetHeader>
            <SheetBody>
              <dl className="grid grid-cols-2 gap-2 text-body-sm">
                <dt className="text-muted-foreground">Tickets</dt>
                <dd className="text-end">2 early bird</dd>
                <dt className="text-muted-foreground">Total</dt>
                <dd className="text-end tabular-nums">900 kr</dd>
              </dl>
            </SheetBody>
            <SheetFooter>
              <SheetClose render={<Button />}>Done</SheetClose>
            </SheetFooter>
          </SheetContent>
        </Sheet>
      ))}
    </div>
  );
}
