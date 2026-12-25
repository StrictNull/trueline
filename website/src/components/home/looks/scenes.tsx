import type { ReactNode } from "react";
import { Badge } from "@/components/ui/badge";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { Switch } from "@/components/ui/switch";

/**
 * A small scene for each look. All of them are the same components, and none knows which look it is in.
 * Switches and progress bars are only connected to their label once the page runs, so they carry their name until then.
 */
export const SCENES: Record<string, ReactNode> = {
  ledger: (
    <ul className="divide-y-thin divide-border border-y-thin border-border text-label-md">
      {(["1042 Paid", "1043 Overdue", "1044 Paid", "1045 Paid", "1046 Sent"] as const).map((invoice) => {
        const [number, status] = invoice.split(" ");
        return (
          <li key={number} className="flex items-center justify-between py-inset-cell">
            <span className="tabular-nums">Invoice {number}</span>
            <Badge status={status === "Paid" ? "success" : status === "Overdue" ? "danger" : "neutral"}>{status}</Badge>
          </li>
        );
      })}
    </ul>
  ),
  gazette: (
    <div className="border-t-thick border-foreground pt-4">
      <p className="font-heading text-title-md">The night train is back</p>
      <p className="mt-3 text-body-md">For the first time in nineteen years, you can fall asleep in the city and wake up by the sea.</p>
    </div>
  ),
  poster: (
    <div className="rounded-card border border-thin border-foreground bg-primary p-inset-md text-primary-foreground shadow-raised">
      <p className="font-heading text-title-lg leading-none">Brass on the pier</p>
      <p className="mt-4 text-balance text-label-md">Friday 22 May, doors at 19:00</p>
    </div>
  ),
  pebble: (
    <div className="flex flex-col gap-stack-md rounded-card bg-card p-inset-md text-card-foreground shadow-raised">
      {["Dim the lights", "Play the rain"].map((name, i) => (
        <Field key={name} orientation="horizontal" className="justify-between">
          <FieldLabel>{name}</FieldLabel>
          <Switch aria-label={name} defaultChecked={i === 0} />
        </Field>
      ))}
      <Progress label="Tea" aria-label="Tea" value={70} valueText="2 min left" />
    </div>
  ),
  console: (
    <div className="flex flex-col gap-stack-md rounded-card border border-thin border-border p-inset-md">
      <p className="whitespace-pre-line font-mono text-code-md">{"$ bun run ship\nbuilt in 1.4 s\n3 regions ready"}</p>
      <Progress label="Rollout" aria-label="Rollout" value={82} />
      <Badge status="success" className="self-start">
        Healthy
      </Badge>
    </div>
  ),
  civic: (
    <Field>
      <FieldLabel>Your postcode</FieldLabel>
      <Input defaultValue="5003" inputMode="numeric" autoComplete="off" />
      <FieldDescription>We use it to find the office closest to you.</FieldDescription>
    </Field>
  ),
};
