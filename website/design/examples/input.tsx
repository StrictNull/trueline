import { Search, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { Input, InputGroup, InputIcon, type InputProps, InputUnit } from "@/components/ui/input";

/** Always with a visible label. */
export default function Example(props: InputProps) {
  return (
    <Field className="max-w-form">
      <FieldLabel>Event name</FieldLabel>
      <Input defaultValue="Autumn concert" {...props} />
    </Field>
  );
}

/** The icon repeats what the label says. */
export function WithIcon() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Find an order</FieldLabel>
      <InputGroup>
        <InputIcon>
          <Search />
        </InputIcon>
        <Input placeholder="Name, email or order number" />
      </InputGroup>
    </Field>
  );
}

/** Screen readers read the unit after the label. */
export function WithUnit() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Ticket price</FieldLabel>
      <InputGroup>
        <Input inputMode="decimal" defaultValue="250" />
        <InputUnit>NOK</InputUnit>
      </InputGroup>
      <FieldDescription>Including VAT.</FieldDescription>
    </Field>
  );
}

/** A small button fits inside the box. */
export function WithButton() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Discount code</FieldLabel>
      <InputGroup>
        <Input defaultValue="EARLYBIRD" />
        <Button variant="ghost" size="sm" iconOnly aria-label="Clear discount code">
          <X aria-hidden />
        </Button>
      </InputGroup>
    </Field>
  );
}

/** Say what is wrong and how to put it right. */
export function WithError() {
  return (
    <Field invalid className="max-w-form">
      <FieldLabel>Email</FieldLabel>
      <Input type="email" autoComplete="email" defaultValue="ingrid@example" />
      <FieldError match>Write the whole address, such as ingrid@example.com.</FieldError>
    </Field>
  );
}

/** People can read and copy the text, but not change it. */
export function ReadOnly() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Order number</FieldLabel>
      <Input readOnly defaultValue="TL-20418" />
    </Field>
  );
}
