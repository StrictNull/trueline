import { CalendarPlus, SearchX } from "lucide-react";
import type { ComponentProps } from "react";
import { Button, ButtonLink } from "@/components/ui/button";
import {
  EmptyState,
  EmptyStateAction,
  EmptyStateDescription,
  EmptyStateIcon,
  EmptyStateTitle,
} from "@/components/ui/empty-state";

/** Says what will be here, and how to get started. */
export default function Example(props: ComponentProps<typeof EmptyState>) {
  return (
    <EmptyState {...props}>
      <EmptyStateIcon>
        <CalendarPlus />
      </EmptyStateIcon>
      <EmptyStateTitle>No events yet</EmptyStateTitle>
      <EmptyStateDescription>Add your first event to start selling tickets. You can publish it later.</EmptyStateDescription>
      <EmptyStateAction>
        <Button>Add event</Button>
        <ButtonLink href="#guide" variant="ghost">
          Read the guide
        </ButtonLink>
      </EmptyStateAction>
    </EmptyState>
  );
}

/** A search without results repeats what you searched for, and offers a way back. */
export function NoResults() {
  return (
    <EmptyState>
      <EmptyStateIcon>
        <SearchX />
      </EmptyStateIcon>
      <EmptyStateTitle>No orders match "Solhiem"</EmptyStateTitle>
      <EmptyStateDescription>Check the spelling, or search for an order number.</EmptyStateDescription>
      <EmptyStateAction>
        <Button variant="secondary">Clear search</Button>
      </EmptyStateAction>
    </EmptyState>
  );
}

/** Small enough for a card or a side panel: only a title and a sentence. */
export function Small() {
  return (
    <EmptyState>
      <EmptyStateTitle>No guests have arrived</EmptyStateTitle>
      <EmptyStateDescription>They show up here when their ticket is scanned.</EmptyStateDescription>
    </EmptyState>
  );
}
