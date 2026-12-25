import {
  Combobox,
  ComboboxChip,
  ComboboxChips,
  ComboboxContent,
  ComboboxInput,
  type ComboboxInputProps,
  ComboboxItem,
} from "@/components/ui/combobox";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";

type Guest = { value: string; label: string };

const guests: Guest[] = [
  { value: "1", label: "Amina Yusuf" },
  { value: "2", label: "Erik Solberg" },
  { value: "3", label: "Ingrid Haugen" },
  { value: "4", label: "Jonas Lie" },
  { value: "5", label: "Kari Nordmann" },
  { value: "6", label: "Mateusz Nowak" },
  { value: "7", label: "Sofia Berg" },
];

/** Type to search. Each item has a value and a label. */
export default function Example(props: ComboboxInputProps) {
  return (
    <Field className="max-w-form">
      <FieldLabel>Guest</FieldLabel>
      <Combobox items={guests}>
        <ComboboxInput placeholder="Search by name" {...props} />
        <ComboboxContent empty="No guests with that name.">
          {(guest: Guest) => (
            <ComboboxItem key={guest.value} value={guest}>
              {guest.label}
            </ComboboxItem>
          )}
        </ComboboxContent>
      </Combobox>
    </Field>
  );
}

/** With `multiple`, every choice becomes a chip. Backspace removes the last one. */
export function Multiple() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Guests at the table</FieldLabel>
      <Combobox items={guests} multiple defaultValue={[guests[0], guests[4]]}>
        <ComboboxChips placeholder="Search by name">
          {(guest: Guest) => <ComboboxChip key={guest.value}>{guest.label}</ComboboxChip>}
        </ComboboxChips>
        <ComboboxContent empty="No guests with that name.">
          {(guest: Guest) => (
            <ComboboxItem key={guest.value} value={guest}>
              {guest.label}
            </ComboboxItem>
          )}
        </ComboboxContent>
      </Combobox>
      <FieldDescription>They get their tickets in the same email.</FieldDescription>
    </Field>
  );
}

/** The message stands next to the field and says what to do. */
export function WithError() {
  return (
    <Field invalid className="max-w-form">
      <FieldLabel>Contact person</FieldLabel>
      <Combobox items={guests}>
        <ComboboxInput placeholder="Search by name" />
        <ComboboxContent empty="No guests with that name.">
          {(guest: Guest) => (
            <ComboboxItem key={guest.value} value={guest}>
              {guest.label}
            </ComboboxItem>
          )}
        </ComboboxContent>
      </Combobox>
      <FieldError match>Choose who we can call on the day.</FieldError>
    </Field>
  );
}
