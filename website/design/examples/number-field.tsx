import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { NumberField, type NumberFieldProps } from "@/components/ui/number-field";

/** The buttons stop at the lowest and highest value. */
export default function Example(props: NumberFieldProps) {
  return (
    <Field className="max-w-form">
      <FieldLabel>Tickets</FieldLabel>
      <NumberField defaultValue={2} min={1} max={8} {...props} />
      <FieldDescription>Up to 8 per order.</FieldDescription>
    </Field>
  );
}

/** `format` adds a currency, a unit or a percent sign, and follows the reader's language. */
export function Currency() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Ticket price</FieldLabel>
      <NumberField defaultValue={250} min={0} step={10} format={{ style: "currency", currency: "NOK" }} />
    </Field>
  );
}

/** Says which numbers are allowed. */
export function WithError() {
  return (
    <Field invalid className="max-w-form">
      <FieldLabel>Places in the hall</FieldLabel>
      <NumberField defaultValue={0} min={0} />
      <FieldError match>Write a number above 0.</FieldError>
    </Field>
  );
}
