import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import { Slider, type SliderProps } from "@/components/ui/slider";

/** Put the label inside, so it shares a line with the value. */
export default function Example(props: SliderProps) {
  return (
    <Field className="max-w-form">
      <Slider defaultValue={40} max={200} step={10} {...props}>
        <FieldLabel>Tickets for sale at the door</FieldLabel>
      </Slider>
    </Field>
  );
}

/** Two values give two handles. Say what each one sets. */
export function Range() {
  return (
    <Field className="max-w-form">
      <Slider
        defaultValue={[150, 450]}
        max={800}
        step={50}
        format={{ style: "currency", currency: "NOK", maximumFractionDigits: 0 }}
        handleNames={["Lowest price", "Highest price"]}
      >
        <FieldLabel>Ticket price</FieldLabel>
      </Slider>
      <FieldDescription>Events outside this range are hidden.</FieldDescription>
    </Field>
  );
}

/** Says why it cannot be changed. */
export function Disabled() {
  return (
    <Field className="max-w-form" disabled>
      <Slider defaultValue={0.1} max={0.5} step={0.05} format={{ style: "percent" }}>
        <FieldLabel>Group discount</FieldLabel>
      </Slider>
      <FieldDescription>Sales have started, so the discount is locked.</FieldDescription>
    </Field>
  );
}
