"use client";

import { Accordion as BaseAccordion } from "@base-ui/react/accordion";
import { ChevronDown } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";

type Styled<T> = Omit<T, "className"> & { className?: string };

export type AccordionProps = Styled<ComponentProps<typeof BaseAccordion.Root>>;

export function Accordion({ className, ...props }: AccordionProps) {
  return <BaseAccordion.Root data-slot="accordion" className={cn("flex w-full flex-col", className)} {...props} />;
}

export function AccordionItem({ className, ...props }: Styled<ComponentProps<typeof BaseAccordion.Item>>) {
  return (
    <BaseAccordion.Item
      data-slot="accordion-item"
      className={cn("border-border border-b-thin last:border-b-0", className)}
      {...props}
    />
  );
}

export type AccordionTriggerProps = Styled<ComponentProps<typeof BaseAccordion.Trigger>> & {
  /** The level that fits the page: 2 right below the page title, 3 inside a section. */
  headingLevel?: 2 | 3 | 4 | 5 | 6;
};

export function AccordionTrigger({ headingLevel = 3, className, children, ...props }: AccordionTriggerProps) {
  const Heading = `h${headingLevel}` as const;
  return (
    <BaseAccordion.Header render={<Heading />} className="flex">
      <BaseAccordion.Trigger
        data-slot="accordion-trigger"
        className={cn(
          "group/trigger flex min-h-control-lg flex-1 cursor-pointer items-center justify-between gap-inline-md rounded-control py-inset-sm text-start",
          "text-label-md text-foreground hover:underline hover:underline-offset-4 pointer-coarse:min-h-target-touch",
          "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
          "data-disabled:cursor-not-allowed data-[disabled]:no-underline data-disabled:opacity-disabled",
          className,
        )}
        {...props}
      >
        {children}
        <ChevronDown
          aria-hidden
          data-slot="accordion-icon"
          className="size-icon-md shrink-0 text-muted-foreground transition-overlay group-data-panel-open/trigger:-scale-y-100"
        />
      </BaseAccordion.Trigger>
    </BaseAccordion.Header>
  );
}

export function AccordionPanel({ className, children, ...props }: Styled<ComponentProps<typeof BaseAccordion.Panel>>) {
  return (
    <BaseAccordion.Panel
      data-slot="accordion-panel"
      // Only cuts off what is below it, so the ring around a field or a link shows at the sides too. The space above is also for that.
      className="h-(--accordion-panel-height) overflow-y-clip text-body-sm text-muted-foreground transition-[height] duration-normal ease-enter data-ending-style:h-0 data-starting-style:h-0"
      {...props}
    >
      {/* Padding below or above it on the panel itself would keep it from closing all the way. */}
      <div className={cn("max-w-reading pt-1 pb-stack-md", className)}>{children}</div>
    </BaseAccordion.Panel>
  );
}
