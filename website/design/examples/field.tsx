import { Form } from "@base-ui/react/form";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Field, FieldControl, FieldDescription, FieldError, FieldLabel, type FieldProps, FieldText } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";

/** The label, the description and the error are connected to the control without ids. */
export default function Example({ orientation, ...props }: FieldProps) {
  return orientation === "horizontal" ? (
    <Field orientation="horizontal" className="max-w-form" {...props}>
      <Checkbox />
      <FieldText>
        <FieldLabel>Show remaining tickets</FieldLabel>
        <FieldDescription>Guests see how many are left when fewer than 20 remain.</FieldDescription>
      </FieldText>
    </Field>
  ) : (
    <Field className="max-w-form" {...props}>
      <FieldLabel>Event name</FieldLabel>
      <Input defaultValue="Autumn concert" />
      <FieldDescription>Printed on the ticket and shown in search.</FieldDescription>
    </Field>
  );
}

/** Say in words which fields are optional or required. */
export function Optional() {
  return (
    <Field className="max-w-form">
      <FieldLabel mark="Optional">Phone number</FieldLabel>
      <Input type="tel" autoComplete="tel" />
      <FieldDescription>Only used if the event is moved or cancelled.</FieldDescription>
    </Field>
  );
}

/** Use `match` to show a message you control. It says what is wrong and how to fix it. */
export function WithError() {
  return (
    <Field invalid className="max-w-form">
      <FieldLabel>Email</FieldLabel>
      <Input type="email" defaultValue="kari.nordmann" autoComplete="email" />
      <FieldError match>Add the part after the @, such as kari@example.com.</FieldError>
    </Field>
  );
}

/** A setting: text first and the switch at the end. */
export function Setting() {
  return (
    <Field orientation="horizontal" className="max-w-form">
      <FieldText>
        <FieldLabel>Waiting list</FieldLabel>
        <FieldDescription>Let guests sign up when the event is sold out.</FieldDescription>
      </FieldText>
      <Switch defaultChecked />
    </Field>
  );
}

/** A control that is not from Trueline goes in a `FieldControl`, as it is. This one is part of the browser. */
export function OtherControl() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Ticket colour</FieldLabel>
      <FieldControl
        render={
          <input
            type="color"
            defaultValue="#4338ca"
            className="h-control-md cursor-pointer rounded-control border border-thin border-input bg-field p-1 outline-none focus-visible:outline-focus focus-visible:outline-offset-0 focus-visible:outline-ring focus-visible:outline-solid pointer-coarse:min-h-target-touch"
          />
        }
      />
      <FieldDescription>Fills the top of every ticket.</FieldDescription>
    </Field>
  );
}

/** Inside a form, errors appear when it is sent, and the first wrong field gets focus. */
export function InForm() {
  return (
    <Form className="flex max-w-form flex-col items-start gap-stack-md" onSubmit={(event) => event.preventDefault()}>
      <Field name="venue">
        <FieldLabel mark="Required">Venue</FieldLabel>
        <Input required />
        <FieldError match="valueMissing">Write where the event takes place.</FieldError>
      </Field>
      <Button type="submit">Save event</Button>
    </Form>
  );
}
