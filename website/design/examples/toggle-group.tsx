import { AlignCenter, AlignLeft, AlignRight, Bold, CalendarDays, Italic, List, Underline } from "lucide-react";
import { ToggleGroup, ToggleGroupItem, type ToggleGroupProps } from "@/components/ui/toggle-group";

/** A few choices that take effect right away. */
export default function Example(props: ToggleGroupProps) {
  return (
    <ToggleGroup aria-label="Show orders from" defaultValue={["week"]} {...props}>
      <ToggleGroupItem value="day">Day</ToggleGroupItem>
      <ToggleGroupItem value="week">Week</ToggleGroupItem>
      <ToggleGroupItem value="month">Month</ToggleGroupItem>
    </ToggleGroup>
  );
}

/** Switches between views of the same thing. One is always chosen. */
export function Segmented() {
  return (
    <ToggleGroup variant="segmented" aria-label="View" defaultValue={["list"]}>
      <ToggleGroupItem value="list">
        <List aria-hidden />
        List
      </ToggleGroupItem>
      <ToggleGroupItem value="calendar">
        <CalendarDays aria-hidden />
        Calendar
      </ToggleGroupItem>
    </ToggleGroup>
  );
}

/** Any number can be on at the same time. Items with only an icon need a name. */
export function Multiple() {
  return (
    <ToggleGroup multiple aria-label="Text style" defaultValue={["bold", "italic"]}>
      <ToggleGroupItem value="bold" aria-label="Bold">
        <Bold aria-hidden />
      </ToggleGroupItem>
      <ToggleGroupItem value="italic" aria-label="Italic">
        <Italic aria-hidden />
      </ToggleGroupItem>
      <ToggleGroupItem value="underline" aria-label="Underline">
        <Underline aria-hidden />
      </ToggleGroupItem>
    </ToggleGroup>
  );
}

/** Small and with only icons, for a toolbar. */
export function Icons() {
  return (
    <ToggleGroup variant="segmented" size="sm" aria-label="Align text" defaultValue={["start"]}>
      <ToggleGroupItem value="start" aria-label="Align to the start">
        <AlignLeft aria-hidden className="rtl:-scale-x-100" />
      </ToggleGroupItem>
      <ToggleGroupItem value="center" aria-label="Align to the centre">
        <AlignCenter aria-hidden />
      </ToggleGroupItem>
      <ToggleGroupItem value="end" aria-label="Align to the end">
        <AlignRight aria-hidden className="rtl:-scale-x-100" />
      </ToggleGroupItem>
    </ToggleGroup>
  );
}
