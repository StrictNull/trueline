// The forms that forms.test.mjs sends.
import "../lab/styles.css";
import { Form } from "@base-ui/react/form";
import { useState } from "react";
import { createRoot } from "react-dom/client";
import { Field, FieldControl, FieldDescription, FieldError, FieldItem, FieldLabel } from "@trueline/ui/field";
import { Radio, RadioCard, RadioGroup } from "@trueline/ui/radio-group";

function Delivery({ id, field, ...props }) {
  return (
    <form
      id={id}
      onSubmit={(event) => {
        event.preventDefault();
        (window.sent ??= {})[id] = [...new FormData(event.currentTarget)];
      }}
    >
      <Field {...field}>
        <FieldLabel>Ticket delivery</FieldLabel>
        <RadioGroup {...props}>
          {["email", "door"].map((value) => (
            <FieldItem key={value}>
              <Radio value={value} />
              <FieldLabel>{value}</FieldLabel>
            </FieldItem>
          ))}
        </RadioGroup>
      </Field>
      <button type="submit">Send</button>
    </form>
  );
}

/** The input or the textarea of an app, which knows nothing of the fields here. */
function OwnInput({ as: Control = "input", className, ...props }) {
  return <Control data-slot="own-input" className={["own", className].filter(Boolean).join(" ")} {...props} />;
}

function Own({ id, name, children }) {
  return (
    <Form id={id} onFormSubmit={(values) => ((window.sent ??= {})[id] = Object.entries(values))}>
      <Field name={name}>
        <FieldLabel>Email</FieldLabel>
        <FieldControl render={children} />
        <FieldDescription>The ticket goes here.</FieldDescription>
        <FieldError match="valueMissing">Write your email address.</FieldError>
      </Field>
      <button type="submit">Send</button>
    </Form>
  );
}

function OwnWithValue() {
  const [value, setValue] = useState("");
  return (
    <>
      <Own id="own-value" name="email">
        <OwnInput value={value} onChange={(event) => setValue(event.target.value)} required />
      </Own>
      <button type="button" id="fill" onClick={() => setValue("kari@example.com")}>Fill in</button>
    </>
  );
}

createRoot(document.getElementById("root")).render(
  <>
    <Delivery id="unnamed" required />
    <Delivery id="named" required name="delivery" />
    <Delivery id="in-field" required field={{ name: "delivery" }} />
    <Delivery id="optional" />
    <Field>
      <FieldLabel>Seats</FieldLabel>
      <RadioGroup id="cards">
        <RadioCard value="front">
          <FieldLabel>Front row</FieldLabel>
        </RadioCard>
        <RadioCard value="back" disabled>
          <FieldLabel>Back row</FieldLabel>
        </RadioCard>
      </RadioGroup>
    </Field>
    <Own id="own" name="email">
      <OwnInput type="email" required />
    </Own>
    <Own id="own-id">
      <OwnInput id="email" name="email" className="wide" type="email" required />
    </Own>
    <Own id="own-textarea" name="email">
      <OwnInput as="textarea" required />
    </Own>
    <OwnWithValue />
    <Own id="own-disabled" name="email">
      <OwnInput defaultValue="kari@example.com" disabled />
    </Own>
  </>,
);
