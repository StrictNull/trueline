import { Field, FieldDescription, FieldError, FieldItem, FieldLabel } from "@/components/ui/field";
import { Radio, RadioCard, RadioGroup, type RadioGroupProps } from "@/components/ui/radio-group";

const deliveries = [
  { value: "email", label: "Email" },
  { value: "text", label: "Text message" },
  { value: "door", label: "Collect at the door" },
];

/** Show every choice, and choose the most common one from the start. */
export default function Example(props: RadioGroupProps<string>) {
  return (
    <Field className="max-w-form">
      <FieldLabel>Ticket delivery</FieldLabel>
      <RadioGroup defaultValue="email" {...props}>
        {deliveries.map((delivery) => (
          <FieldItem key={delivery.value}>
            <Radio value={delivery.value} />
            <FieldLabel>{delivery.label}</FieldLabel>
          </FieldItem>
        ))}
      </RadioGroup>
    </Field>
  );
}

/** Cards give each choice room for an explanation. */
export function Cards() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Ticket type</FieldLabel>
      <RadioGroup defaultValue="standard">
        <RadioCard value="standard">
          <FieldLabel>Standard</FieldLabel>
          <FieldDescription>Entry from 19:00 and a free seat in the hall.</FieldDescription>
        </RadioCard>
        <RadioCard value="early">
          <FieldLabel>Early entry</FieldLabel>
          <FieldDescription>Entry from 18:00, before the doors open for everyone.</FieldDescription>
        </RadioCard>
        <RadioCard value="crew" disabled>
          <FieldLabel>Crew</FieldLabel>
          <FieldDescription>Only for people on the crew list.</FieldDescription>
        </RadioCard>
      </RadioGroup>
    </Field>
  );
}

/** Without a default, say so when nothing is chosen. */
export function WithError() {
  return (
    <Field invalid className="max-w-form">
      <FieldLabel>Is the event indoors?</FieldLabel>
      <RadioGroup>
        <FieldItem>
          <Radio value="yes" />
          <FieldLabel>Yes</FieldLabel>
        </FieldItem>
        <FieldItem>
          <Radio value="no" />
          <FieldLabel>No, guests should dress for the weather</FieldLabel>
        </FieldItem>
      </RadioGroup>
      <FieldError match>Choose yes or no.</FieldError>
    </Field>
  );
}
