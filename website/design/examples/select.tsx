import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectSeparator,
  SelectTrigger,
  type SelectTriggerProps,
  SelectValue,
} from "@/components/ui/select";

const venues = [
  { value: "main-hall", label: "Main hall" },
  { value: "garden", label: "Garden stage" },
  { value: "cellar", label: "Cellar bar" },
  { value: "library", label: "Library" },
];

/** `items` gives the closed select its labels. */
export default function Example(props: SelectTriggerProps) {
  return (
    <Field className="max-w-form">
      <FieldLabel>Venue</FieldLabel>
      <Select items={venues} defaultValue="garden">
        <SelectTrigger {...props}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {venues.map((venue) => (
            <SelectItem key={venue.value} value={venue.value}>
              {venue.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

const reports = [
  { group: "Sales", items: [{ value: "orders", label: "Orders" }, { value: "refunds", label: "Refunds" }] },
  { group: "Guests", items: [{ value: "attendance", label: "Attendance" }, { value: "answers", label: "Answers" }] },
];

/** Group a longer list, and tell people what to choose before they have chosen. */
export function Grouped() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Report</FieldLabel>
      <Select items={reports}>
        <SelectTrigger>
          <SelectValue placeholder="Choose a report" />
        </SelectTrigger>
        <SelectContent>
          {reports.map(({ group, items }, index) => (
            <SelectGroup key={group}>
              {index > 0 && <SelectSeparator />}
              <SelectLabel>{group}</SelectLabel>
              {items.map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectGroup>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

/** The message stands next to the field and says what to do. */
export function WithError() {
  return (
    <Field invalid className="max-w-form">
      <FieldLabel>Venue</FieldLabel>
      <Select items={venues}>
        <SelectTrigger>
          <SelectValue placeholder="Choose a venue" />
        </SelectTrigger>
        <SelectContent>
          {venues.map((venue) => (
            <SelectItem key={venue.value} value={venue.value}>
              {venue.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <FieldError match>Choose where the event takes place.</FieldError>
    </Field>
  );
}
