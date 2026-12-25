import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { Textarea, type TextareaProps } from "@/components/ui/textarea";

/** Starts at three lines and grows while people write. */
export default function Example(props: TextareaProps) {
  return (
    <Field className="max-w-form">
      <FieldLabel>Message to guests</FieldLabel>
      <Textarea {...props} />
      <FieldDescription>Sent with the ticket. You can change it until the first sale.</FieldDescription>
    </Field>
  );
}

/** One row is as tall as an input, for short notes that may grow. */
export function OneRow() {
  return (
    <Field className="max-w-form">
      <FieldLabel mark="Optional">Note on the order</FieldLabel>
      <Textarea rows={1} defaultValue="Needs a seat near the entrance." />
    </Field>
  );
}

/** Say how much is allowed, and what to do about it. */
export function WithError() {
  return (
    <Field invalid className="max-w-form">
      <FieldLabel>Reason for the refund</FieldLabel>
      <Textarea rows={2} defaultValue="Ill" />
      <FieldError match>Write at least one full sentence, so the guest understands why.</FieldError>
    </Field>
  );
}
