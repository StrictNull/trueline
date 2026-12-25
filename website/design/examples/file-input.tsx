import { useState } from "react";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { FileInput, type FileInputProps } from "@/components/ui/file-input";

/** Says what is allowed before people choose. Anything else is refused with a message. */
export default function Example(props: FileInputProps) {
  return (
    <Field className="max-w-form">
      <FieldLabel>Event programme</FieldLabel>
      <FileInput accept=".pdf,image/*" maxSize={5 * 1024 * 1024} hint="PDF or image, up to 5 MB" {...props} />
    </Field>
  );
}

/** With `value` and `onValueChange` the app has the files. New ones are added to the list. */
export function Attachments() {
  const [files, setFiles] = useState(() => [
    new File([new Uint8Array(248_000)], "venue-map.pdf", { type: "application/pdf", lastModified: 1 }),
    new File([new Uint8Array(1_300_000)], "guest-list-autumn-concert.csv", { type: "text/csv", lastModified: 2 }),
  ]);
  return (
    <Field className="max-w-form">
      <FieldLabel mark="Optional">Attachments</FieldLabel>
      <FileInput multiple value={files} onValueChange={setFiles} maxSize={10 * 1024 * 1024} hint="Up to 10 MB each" />
      <FieldDescription>Sent to guests together with the ticket.</FieldDescription>
    </Field>
  );
}

/** One row. `preview` shows the photo people have now, until they choose another. */
export function ProfilePhoto() {
  return (
    <Field className="max-w-form">
      <FieldLabel>Profile photo</FieldLabel>
      <FileInput
        variant="compact"
        accept="image/png,image/jpeg"
        maxSize={2 * 1024 * 1024}
        preview={<span className="text-caption-md text-foreground">KN</span>}
        emptyLabel="Your initials"
        chooseLabel="Choose photo"
        replaceLabel="Replace photo"
      />
      <FieldDescription>PNG or JPEG, up to 2 MB. Shown to guests who contact you.</FieldDescription>
    </Field>
  );
}

/** A missing file is an error from the field. Say what to choose. */
export function WithError() {
  return (
    <Field invalid className="max-w-form">
      <FieldLabel>Receipt</FieldLabel>
      <FileInput variant="compact" accept=".pdf" required />
      <FieldError match>Choose the receipt for order TL-20418, as a PDF.</FieldError>
    </Field>
  );
}
