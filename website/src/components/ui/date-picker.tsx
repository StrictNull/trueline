"use client";

import { Input as BaseInput } from "@base-ui/react/input";
import { Popover as BasePopover } from "@base-ui/react/popover";
import { CalendarDays, ChevronLeft, ChevronRight } from "lucide-react";
import { type ComponentProps, type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import { cn, popupHome } from "@/lib/trueline";
import { Button } from "@/components/ui/button";
import { InputGroup, type InputProps } from "@/components/ui/input";

const DAY = 86_400_000;

/** Counts in UTC, where every day is 24 hours. Nothing for text that is not a date. */
function parse(date: string | undefined) {
  const time = /^\d{4}-\d\d-\d\d$/.test(date ?? "") ? Date.parse(`${date}T00:00:00Z`) : Number.NaN;
  return Number.isNaN(time) ? undefined : new Date(time);
}

const format = (date: Date) => date.toISOString().slice(0, 10);

function addDays(date: string, days: number) {
  return format(new Date(Date.parse(date) + days * DAY));
}

/** 31 January and one month is the last day of February. */
function addMonths(date: string, months: number) {
  const next = new Date(date);
  next.setUTCDate(1);
  next.setUTCMonth(next.getUTCMonth() + months + 1, 0);
  next.setUTCDate(Math.min(new Date(date).getUTCDate(), next.getUTCDate()));
  return format(next);
}

/** The day it is where the person is. */
function getToday() {
  const now = new Date();
  return format(new Date(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate())));
}

// For browsers that do not know the first day of the week. Everywhere else it is Monday.
const SUNDAY = "AG AS BD BR BS BT BW BZ CA CO DM DO ET GT GU HK HN ID IL IN JM JP KE KH KR LA MH MM MO MT MX MZ NI NP PA PE PH PK PR PT PY SA SG SV TH TT TW UM US VE VI WS YE ZA ZW";
const SATURDAY = "AF BH DJ DZ EG IQ IR JO KW LY OM QA SD SY";

type WeekInfo = { firstDay: number };

/** 0 is Sunday. */
function firstDayOfWeek(locale: string) {
  const info = new Intl.Locale(locale) as Intl.Locale & { getWeekInfo?: () => WeekInfo; weekInfo?: WeekInfo };
  const known = info.getWeekInfo?.() ?? info.weekInfo;
  if (known) return known.firstDay % 7;
  const region = info.maximize().region ?? "";
  return SUNDAY.includes(region) ? 0 : SATURDAY.includes(region) ? 6 : 1;
}

function useNames(locale: string) {
  const text = (options: Intl.DateTimeFormatOptions) => {
    const names = new Intl.DateTimeFormat(locale, { ...options, calendar: "gregory", timeZone: "UTC" });
    return (date: string) => names.format(new Date(date));
  };
  const numbers = new Intl.NumberFormat(locale, { useGrouping: false });
  return {
    month: text({ month: "long", year: "numeric" }),
    weekday: text({ weekday: "long" }),
    // Some languages end a short name with a full stop.
    shortWeekday: (date: string) => text({ weekday: "short" })(date).replace(/\.$/, ""),
    full: text({ weekday: "long", day: "numeric", month: "long", year: "numeric" }),
    day: (date: string) => numbers.format(new Date(date).getUTCDate()),
  };
}

type CalendarOptions = {
  /** The first date people can choose, such as "2027-05-22". */
  min?: string | undefined;
  /** The last date people can choose. */
  max?: string | undefined;
  /** Refuses single dates, such as days that are sold out. They can still be reached and read. */
  isDisabled?: ((date: string) => boolean) | undefined;
  /** The language of the page. Decides the names and the first day of the week. */
  locale?: string | undefined;
  previousLabel?: string | undefined;
  nextLabel?: string | undefined;
};

export type CalendarProps = Omit<ComponentProps<"div">, "defaultValue" | "children"> &
  CalendarOptions & {
    /** An ISO date, such as "2027-05-22". An empty text is no date. */
    value?: string;
    defaultValue?: string;
    onValueChange?: (value: string) => void;
    headingLevel?: 2 | 3 | 4 | 5 | 6;
  };

/** One month to choose a date from. */
export function Calendar({
  value: controlled,
  defaultValue = "",
  onValueChange,
  min,
  max,
  isDisabled,
  locale = "en",
  previousLabel = "Previous month",
  nextLabel = "Next month",
  headingLevel = 2,
  className,
  ...props
}: CalendarProps) {
  const id = useId();
  const grid = useRef<HTMLTableElement>(null);
  const moved = useRef(false);
  const today = getToday();
  const [own, setOwn] = useState(defaultValue);
  const value = controlled ?? own;

  // The one day Tab goes to. Its month is the month on screen.
  const [active, setActive] = useState(() => {
    if (parse(value)) return value;
    if (parse(min) && today < min!) return min!;
    return parse(max) && today > max! ? max! : today;
  });
  const [shown, setShown] = useState(value);
  if (shown !== value) {
    setShown(value);
    if (parse(value)) setActive(value);
  }

  useEffect(() => {
    if (moved.current) grid.current?.querySelector<HTMLElement>("[tabindex='0']")?.focus();
    moved.current = false;
  }, [active]);

  const names = useNames(locale);
  const month = active.slice(0, 7);
  const first = `${month}-01`;
  const weekStart = firstDayOfWeek(locale);
  const weekday = (date: string) => (new Date(date).getUTCDay() - weekStart + 7) % 7;
  const start = Date.parse(first) - weekday(first) * DAY;
  const daysOf = (week: number) => Array.from({ length: 7 }, (_, day) => format(new Date(start + (week * 7 + day) * DAY)));
  // Always six weeks, so nothing on the page moves when the month changes.
  const weeks = Array.from({ length: 6 }, (_, week) => daysOf(week));

  const unavailable = (date: string) => Boolean((min && date < min) || (max && date > max) || isDisabled?.(date));

  function go(next: () => string) {
    try {
      const date = next();
      if (parse(date)) return setActive(date), date !== active;
    } catch {
      // Before the first or after the last year there is.
    }
    return false;
  }

  function choose(date: string) {
    setActive(date);
    if (unavailable(date)) return;
    setOwn(date);
    onValueChange?.(date);
  }

  function onKeyDown(event: KeyboardEvent<HTMLTableElement>) {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const forward = getComputedStyle(event.currentTarget).direction === "rtl" ? -1 : 1;
    const months = event.shiftKey ? 12 : 1;
    const moves: Record<string, () => string> = {
      ArrowLeft: () => addDays(active, -forward),
      ArrowRight: () => addDays(active, forward),
      ArrowUp: () => addDays(active, -7),
      ArrowDown: () => addDays(active, 7),
      Home: () => addDays(active, -weekday(active)),
      End: () => addDays(active, 6 - weekday(active)),
      PageUp: () => addMonths(active, -months),
      PageDown: () => addMonths(active, months),
    };
    const move = moves[event.key];
    if (event.key === "Enter" || event.key === " ") choose(active);
    else if (move) moved.current = go(move);
    else return;
    event.preventDefault();
  }

  const Heading = `h${headingLevel}` as const;

  return (
    <div
      data-slot="date-picker-calendar"
      className={cn(
        "flex w-[calc(var(--spacing-control-md)*7)] max-w-full flex-col gap-1 pointer-coarse:w-[calc(var(--spacing-target-touch)*7)]",
        className,
      )}
      {...props}
    >
      <div className="flex items-center justify-between">
        <Button variant="ghost" iconOnly aria-label={previousLabel} onClick={() => go(() => addMonths(active, -1))}>
          <ChevronLeft aria-hidden className="rtl:-scale-x-100" />
        </Button>
        <Heading
          id={id}
          aria-live="polite"
          data-slot="date-picker-heading"
          className="min-w-0 text-center text-label-md first-letter:uppercase"
        >
          {names.month(first)}
        </Heading>
        <Button variant="ghost" iconOnly aria-label={nextLabel} onClick={() => go(() => addMonths(active, 1))}>
          <ChevronRight aria-hidden className="rtl:-scale-x-100" />
        </Button>
      </div>
      <table ref={grid} role="grid" aria-labelledby={id} className="w-full table-fixed border-separate border-spacing-0" onKeyDown={onKeyDown}>
        <thead>
          <tr>
            {daysOf(0).map((date) => (
              <th
                key={weekday(date)}
                scope="col"
                data-slot="date-picker-weekday"
                className="h-control-sm p-0 text-center text-caption-md text-muted-foreground"
              >
                <span aria-hidden>{names.shortWeekday(date)}</span>
                <span className="sr-only">{names.weekday(date)}</span>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {/* Keyed by place, so focus is never lost when the month changes. */}
          {weeks.map((week, index) => (
            <tr key={index}>
              {week.map((date, day) =>
                date.startsWith(month) ? (
                  <td
                    key={day}
                    role="gridcell"
                    data-slot="date-picker-day"
                    tabIndex={date === active ? 0 : -1}
                    aria-label={names.full(date)}
                    aria-selected={date === value}
                    aria-current={date === today ? "date" : undefined}
                    aria-disabled={unavailable(date) || undefined}
                    onClick={() => choose(date)}
                    className={cn(
                      "h-control-md cursor-pointer select-none rounded-control p-0 text-center text-label-md font-regular tabular-nums",
                      "not-aria-selected:hover:bg-accent not-aria-selected:hover:text-accent-foreground not-aria-selected:active:bg-accent-pressed not-aria-selected:active:text-accent-foreground pointer-coarse:h-target-touch",
                      // The line under today and the edge of the chosen day are borders, which high contrast mode keeps.
                      "aria-[current=date]:relative aria-[current=date]:font-semibold",
                      "aria-[current=date]:after:absolute aria-[current=date]:after:inset-x-3 aria-[current=date]:after:bottom-1.5 aria-[current=date]:after:border-b-thick aria-[current=date]:after:border-current",
                      "aria-selected:border aria-selected:border-thin aria-selected:border-primary-border aria-selected:bg-primary aria-selected:text-primary-foreground",
                      "aria-disabled:cursor-not-allowed aria-disabled:line-through not-aria-selected:aria-disabled:bg-ghost not-aria-selected:aria-disabled:text-disabled-foreground",
                      "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
                    )}
                  >
                    {names.day(date)}
                  </td>
                ) : (
                  <td key={day} className="h-control-md p-0 pointer-coarse:h-target-touch" />
                ),
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export type DatePickerProps = Omit<InputProps, "type" | "value" | "defaultValue" | "min" | "max" | "render" | "children"> &
  CalendarOptions & {
    /** An ISO date, such as "2027-05-22". An empty text is no date. */
    value?: string;
    defaultValue?: string;
    /** Name of the button and of the calendar it opens. */
    openLabel?: string;
  };

/** People can still type a date that `isDisabled` refuses, so check it with `validate` on the field too. */
export function DatePicker({
  size,
  min,
  max,
  isDisabled,
  locale,
  openLabel = "Choose date",
  previousLabel,
  nextLabel,
  readOnly,
  onKeyDown,
  className,
  ...props
}: DatePickerProps) {
  const group = useRef<HTMLDivElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [date, setDate] = useState("");
  const getInput = () => group.current?.querySelector("input");

  function show(next: boolean) {
    if (next) setDate(getInput()?.value ?? "");
    setOpen(next);
  }

  function choose(value: string) {
    const input = getInput();
    if (input && input.value !== value) {
      // As if it was typed, so the field, the form and `onValueChange` all hear about it.
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, value);
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }
    setDate(value);
    setOpen(false);
  }

  return (
    <BasePopover.Root open={open} onOpenChange={show}>
      <BaseInput
        type="date"
        data-slot="date-picker-input"
        min={min}
        max={max}
        readOnly={readOnly}
        className={cn(
          // The frame shows the box and the focus, also in an app that gives every field its own.
          "-ms-px h-full min-w-0 flex-1 cursor-text appearance-none border-0 bg-transparent p-0 text-inherit tabular-nums",
          "outline-none! focus-visible:[box-shadow:none]! disabled:cursor-not-allowed",
          // Phones centre the date.
          "[&::-webkit-calendar-picker-indicator]:hidden [&::-webkit-date-and-time-value]:text-start",
        )}
        onKeyDown={(event) => {
          onKeyDown?.(event);
          if (event.defaultPrevented || readOnly) return;
          // These keys open the browser's own picker.
          if (event.key === " " || event.key === "F4" || (event.altKey && event.key === "ArrowDown")) {
            event.preventDefault();
            show(true);
          }
        }}
        // Everything is made in here, because only the input knows whether the field around it is disabled.
        render={(input, { disabled }) => (
          <InputGroup
            ref={group}
            data-slot="date-picker"
            data-disabled={disabled ? "" : undefined}
            data-readonly={readOnly ? "" : undefined}
            size={size}
            className={cn("has-aria-invalid:border-danger", !readOnly && "pe-1", className)}
          >
            <input {...input} />
            {!readOnly && (
              <BasePopover.Trigger
                data-slot="button"
                aria-label={openLabel}
                disabled={disabled}
                render={<Button variant="ghost" size="sm" iconOnly className={cn(size === "sm" && "h-target-min")} />}
              >
                <CalendarDays aria-hidden />
              </BasePopover.Trigger>
            )}
          </InputGroup>
        )}
        {...props}
      />
      <BasePopover.Portal container={popupHome}>
        <BasePopover.Positioner className="z-dropdown" anchor={group} align="end" sideOffset={4} collisionPadding={8}>
          <BasePopover.Popup
            ref={popup}
            data-slot="date-picker-popup"
            aria-label={openLabel}
            initialFocus={() => popup.current?.querySelector<HTMLElement>("td[tabindex='0']")}
            className={cn(
              "max-h-(--available-height) max-w-(--available-width) overflow-y-auto overscroll-contain p-3",
              "rounded-overlay border border-thin border-border bg-popover text-popover-foreground shadow-overlay outline-none",
              "origin-(--transform-origin) transition-overlay data-starting-style:scale-95 data-starting-style:opacity-0",
              "data-ending-style:scale-95 data-ending-style:opacity-0 data-ending-style:duration-fast",
            )}
          >
            <Calendar
              value={date}
              onValueChange={choose}
              min={min}
              max={max}
              isDisabled={isDisabled}
              locale={locale}
              previousLabel={previousLabel}
              nextLabel={nextLabel}
            />
          </BasePopover.Popup>
        </BasePopover.Positioner>
      </BasePopover.Portal>
    </BasePopover.Root>
  );
}
