import { Field, FieldDescription, FieldError, FieldLabel, FieldText } from "@/components/ui/field";
import { Switch, type SwitchProps } from "@/components/ui/switch";

/** Takes effect at once, without a save button. */
export default function Example(props: SwitchProps) {
  return (
    <Field orientation="horizontal" className="max-w-form">
      <Switch defaultChecked {...props} />
      <FieldLabel>Accept new orders</FieldLabel>
    </Field>
  );
}

/** In a list of settings the text comes first, so the switches line up at the end. */
export function Settings() {
  return (
    <div className="flex max-w-form flex-col gap-stack-md">
      <Field orientation="horizontal">
        <FieldText>
          <FieldLabel>Waiting list</FieldLabel>
          <FieldDescription>Let guests sign up when the event is sold out.</FieldDescription>
        </FieldText>
        <Switch />
      </Field>
      <Field orientation="horizontal">
        <FieldText>
          <FieldLabel>Reminder the day before</FieldLabel>
          <FieldDescription>Sent by email with the address and opening time.</FieldDescription>
        </FieldText>
        <Switch defaultChecked />
      </Field>
      <Field orientation="horizontal" disabled>
        <FieldText>
          <FieldLabel>Refund automatically</FieldLabel>
          <FieldDescription>Connect a bank account to turn this on.</FieldDescription>
        </FieldText>
        <Switch />
      </Field>
    </div>
  );
}

/** When it cannot be turned on yet, say what is missing. */
export function WithError() {
  return (
    <Field invalid orientation="horizontal" className="max-w-form">
      <Switch />
      <FieldText>
        <FieldLabel>Pay out every week</FieldLabel>
        <FieldError match>Add a bank account before you turn this on.</FieldError>
      </FieldText>
    </Field>
  );
}
