"use client";

import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { ScrollArea } from "@base-ui/react/scroll-area";
import { type VariantProps, cva } from "class-variance-authority";
import { X } from "lucide-react";
import type { ComponentProps, ElementType } from "react";
import { closedAnother, cn, popupHome } from "@/lib/trueline";
import { Button } from "@/components/ui/button";

type Styled<T extends ElementType> = Omit<ComponentProps<T>, "className"> & { className?: string };

const contentVariants = cva(
  [
    "relative flex max-h-full w-full flex-col gap-stack-md py-inset-card",
    "rounded-overlay border border-thin border-border bg-popover text-popover-foreground shadow-modal",
    "transition-overlay data-starting-style:scale-95 data-starting-style:opacity-0",
    "data-ending-style:scale-95 data-ending-style:opacity-0 data-ending-style:duration-fast",
    "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
    // A dialog on top of this one has no backdrop of its own.
    "data-nested-dialog-open:after:absolute data-nested-dialog-open:after:inset-0 data-nested-dialog-open:after:rounded-overlay data-nested-dialog-open:after:bg-scrim",
  ],
  {
    variants: { width: { form: "max-w-form", reading: "max-w-reading", content: "max-w-content" } },
    defaultVariants: { width: "form" },
  },
);

export function Dialog<TPayload>({ onOpenChange, ...props }: BaseDialog.Root.Props<TPayload>) {
  return (
    <BaseDialog.Root
      {...props}
      onOpenChange={(open, details) => (closedAnother(details.event) ? details.cancel() : onOpenChange?.(open, details))}
    />
  );
}

export function DialogTrigger(props: ComponentProps<typeof BaseDialog.Trigger>) {
  return <BaseDialog.Trigger data-slot="dialog-trigger" {...props} />;
}

export function DialogClose(props: ComponentProps<typeof BaseDialog.Close>) {
  return <BaseDialog.Close {...props} />;
}

export type DialogContentProps = Styled<typeof BaseDialog.Popup> & VariantProps<typeof contentVariants> & { closeLabel?: string };

export function DialogContent({ width, closeLabel = "Close", className, children, ...props }: DialogContentProps) {
  return (
    // The layer is on the portal, so a menu opened from the dialog lands on top of it.
    <BaseDialog.Portal container={popupHome} className="relative z-modal">
      <BaseDialog.Backdrop
        data-slot="dialog-backdrop"
        className="fixed inset-0 bg-scrim transition-overlay data-starting-style:opacity-0 data-ending-style:opacity-0 data-ending-style:duration-fast"
      />
      <BaseDialog.Viewport className="fixed inset-0 flex items-center justify-center p-4 sm:p-gutter">
        <BaseDialog.Popup data-slot="dialog" className={cn(contentVariants({ width }), className)} {...props}>
          {children}
          {/* Last, so focus starts on the content. */}
          <BaseDialog.Close
            data-slot="dialog-close"
            aria-label={closeLabel}
            className="absolute end-[calc(var(--spacing-inset-card)/2)] top-[calc(var(--spacing-inset-card)/2)]"
            render={<Button variant="ghost" size="sm" iconOnly />}
          >
            <X aria-hidden />
          </BaseDialog.Close>
        </BaseDialog.Popup>
      </BaseDialog.Viewport>
    </BaseDialog.Portal>
  );
}

export function DialogHeader({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="dialog-header"
      // Leaves room for the close button.
      className={cn("flex flex-col gap-stack-sm ps-inset-card pe-[calc(var(--spacing-inset-card)+var(--spacing-control-sm))]", className)}
      {...props}
    />
  );
}

export function DialogTitle({ className, ...props }: Styled<typeof BaseDialog.Title>) {
  return (
    <BaseDialog.Title data-slot="dialog-title" className={cn("text-title-md text-balance wrap-break-word", className)} {...props} />
  );
}

export function DialogDescription({ className, ...props }: Styled<typeof BaseDialog.Description>) {
  return (
    <BaseDialog.Description data-slot="dialog-description" className={cn("text-body-sm text-pretty text-muted-foreground", className)} {...props} />
  );
}

/** Scrolls when the content is long. The lines show that there is more above or below. */
export function DialogBody({ className, children, ...props }: Styled<typeof ScrollArea.Root>) {
  return (
    <ScrollArea.Root
      data-slot="dialog-body"
      className={cn(
        "-my-1 flex min-h-0 flex-auto flex-col border-thin border-transparent border-x-0 transition-control",
        // Windows high contrast mode would show the lines all the time.
        "forced-colors:border-0",
        "data-overflow-y-start:border-t-border data-overflow-y-end:border-b-border",
        className,
      )}
      {...props}
    >
      <ScrollArea.Viewport className="min-h-0 flex-auto overscroll-contain px-inset-card py-1 outline-none focus-visible:-outline-offset-2 focus-visible:outline-focus focus-visible:outline-ring focus-visible:outline-solid">
        {children}
      </ScrollArea.Viewport>
      <ScrollArea.Scrollbar className="flex w-2 justify-center py-1">
        <ScrollArea.Thumb className="w-1 rounded-full bg-border-strong" />
      </ScrollArea.Scrollbar>
    </ScrollArea.Root>
  );
}

export function DialogFooter({ className, ...props }: ComponentProps<"div">) {
  return (
    <div data-slot="dialog-footer" className={cn("flex flex-wrap items-center justify-end gap-inline-md px-inset-card pt-stack-sm", className)} {...props} />
  );
}
