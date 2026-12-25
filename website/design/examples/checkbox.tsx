import { useState } from "react";
import { Checkbox, CheckboxGroup, type CheckboxProps } from "@/components/ui/checkbox";
import { Field, FieldDescription, FieldError, FieldItem, FieldLabel, FieldText } from "@/components/ui/field";

/** One checkbox, with its label beside it. */
export default function Example(props: CheckboxProps) {
  return (
    <Field orientation="horizontal" className="max-w-form">
      <Checkbox defaultChecked {...props} />
      <FieldText>
        <FieldLabel>Send a receipt by email</FieldLabel>
        <FieldDescription>Guests can also download it from the order.</FieldDescription>
      </FieldText>
    </Field>
  );
}

const days = [
  { value: "friday", label: "Friday" },
  { value: "saturday", label: "Saturday" },
  { value: "sunday", label: "Sunday" },
];

/** The group has a label, and so has every checkbox in it. */
export function Group() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Days with entry</FieldLabel>
      <FieldDescription>A guest can use the ticket once a day.</FieldDescription>
      <CheckboxGroup defaultValue={["friday"]}>
        {days.map((day) => (
          <FieldItem key={day.value}>
            <Checkbox value={day.value} />
            <FieldLabel>{day.label}</FieldLabel>
          </FieldItem>
        ))}
      </CheckboxGroup>
    </Field>
  );
}

/** With `parent`, the first checkbox controls the others and is mixed when only some are on. */
export function Mixed() {
  const [value, setValue] = useState(["friday", "saturday"]);
  return (
    <Field className="max-w-form">
      <FieldLabel>Opening days</FieldLabel>
      <CheckboxGroup value={value} onValueChange={setValue} allValues={days.map((day) => day.value)}>
        <FieldItem>
          <Checkbox parent />
          <FieldLabel>Whole weekend</FieldLabel>
        </FieldItem>
        {days.map((day) => (
          <FieldItem key={day.value} className="ms-7">
            <Checkbox value={day.value} />
            <FieldLabel>{day.label}</FieldLabel>
          </FieldItem>
        ))}
      </CheckboxGroup>
    </Field>
  );
}

/** The error stands under the label it belongs to. */
export function WithError() {
  return (
    <Field orientation="horizontal" invalid className="max-w-form">
      <Checkbox />
      <FieldText>
        <FieldLabel>I have read the refund policy</FieldLabel>
        <FieldError match>Read and accept the policy to continue.</FieldError>
      </FieldText>
    </Field>
  );
}
