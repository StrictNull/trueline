import { Info } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverClose,
  PopoverContent,
  type PopoverContentProps,
  PopoverDescription,
  PopoverHeader,
  PopoverTitle,
  PopoverTrigger,
} from "@/components/ui/popover";

/** A small task next to the button that opened it. The page behind stays in use. */
export default function Example(props: PopoverContentProps) {
  return (
    <Popover>
      <PopoverTrigger render={<Button variant="secondary" />}>Set capacity</PopoverTrigger>
      <PopoverContent {...props}>
        <PopoverHeader>
          <PopoverTitle>Capacity</PopoverTitle>
          <PopoverDescription>Ticket sales stop when this many are sold.</PopoverDescription>
        </PopoverHeader>
        <Field>
          <FieldLabel>Number of tickets</FieldLabel>
          <Input defaultValue="250" inputMode="numeric" />
        </Field>
        <div className="flex justify-end gap-inline-md">
          <PopoverClose render={<Button size="sm" />}>Save capacity</PopoverClose>
        </div>
      </PopoverContent>
    </Popover>
  );
}

/** Explains something. Works on touch screens and with a screen reader, which a tooltip does not. */
export function Explanation() {
  return (
    <div className="flex items-center gap-inline-sm text-body-md">
      Booking fee: 25 kr
      <Popover>
        <PopoverTrigger render={<Button variant="ghost" size="sm" iconOnly aria-label="About the booking fee" />}>
          <Info aria-hidden />
        </PopoverTrigger>
        <PopoverContent side="end">
          <PopoverHeader>
            <PopoverTitle>Booking fee</PopoverTitle>
            <PopoverDescription>
              Covers card payments and support. It is added to each ticket and shown to the guest before paying.
            </PopoverDescription>
          </PopoverHeader>
        </PopoverContent>
      </Popover>
    </div>
  );
}
