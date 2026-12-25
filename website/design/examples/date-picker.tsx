import { Form } from "@base-ui/react/form";
import { Button } from "@/components/ui/button";
import { Calendar, DatePicker, type DatePickerProps } from "@/components/ui/date-picker";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";

/** People type the date the way their country writes it, or choose it in the calendar. */
export default function Example(props: DatePickerProps) {
  return (
    <Field className="max-w-form">
      <FieldLabel>Event date</FieldLabel>
      <DatePicker defaultValue="2027-05-22" {...props} />
    </Field>
  );
}

/** With `name`, `required`, `min` and `max` it is checked like any other field in a form. */
export function InForm() {
  return (
    <Form className="flex max-w-form flex-col items-start gap-stack-md" onSubmit={(event) => event.preventDefault()}>
      <Field name="sales-end">
        <FieldLabel>Last day of ticket sales</FieldLabel>
        <DatePicker required min="2027-04-01" max="2027-05-22" locale="en-GB" />
        <FieldDescription>From 1 April to the day of the event, 22 May 2027.</FieldDescription>
        <FieldError match="valueMissing">Choose the last day people can buy tickets.</FieldError>
        <FieldError match="rangeUnderflow">Sales open on 1 April 2027. Choose that day or later.</FieldError>
        <FieldError match="rangeOverflow">The event is on 22 May 2027. Choose that day or earlier.</FieldError>
      </Field>
      <Button type="submit">Save dates</Button>
    </Form>
  );
}

/** Say which dates are possible, not only that this one is wrong. */
export function WithError() {
  return (
    <Field invalid className="max-w-form">
      <FieldLabel>Doors open</FieldLabel>
      <DatePicker defaultValue="2027-05-29" max="2027-05-22" />
      <FieldError match>The event is on 22 May 2027. Choose that day or earlier.</FieldError>
    </Field>
  );
}

const soldOut = ["2027-05-14", "2027-05-15", "2027-05-22"];

/** The calendar alone, when the dates are what the page is about. Days that are sold out can be read, but not chosen. */
export function CalendarOnPage() {
  return (
    <Calendar
      defaultValue="2027-05-21"
      min="2027-05-03"
      max="2027-06-30"
      isDisabled={(date) => soldOut.includes(date)}
      locale="en-GB"
    />
  );
}
