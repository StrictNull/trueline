import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";

/** The dialog from the pictures, as a web page. */
export function Invite() {
  return (
    <Card className="w-100 gap-stack-md p-inset-card">
      <div className="flex flex-col gap-stack-sm">
        <p className="font-heading text-title-md">Invite a guest</p>
        <p className="text-body-sm text-muted-foreground">They get an email with a link to their ticket.</p>
      </div>
      <Field>
        <FieldLabel>Email</FieldLabel>
        <Input type="email" defaultValue="ada@example.com" autoComplete="off" />
      </Field>
      <Field orientation="horizontal">
        <Checkbox defaultChecked />
        <FieldLabel>Remind them the day before</FieldLabel>
      </Field>
      <div className="mt-stack-sm flex justify-end gap-inline-md">
        <Button variant="secondary">Cancel</Button>
        <Button>Send invitation</Button>
      </div>
    </Card>
  );
}
