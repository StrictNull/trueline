"use client";

import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { type VariantProps, cva } from "class-variance-authority";
import { X } from "lucide-react";
import type { ComponentProps, ElementType } from "react";
import { closedAnother, cn, popupHome } from "@/lib/trueline";
import { Button } from "@/components/ui/button";
import { DialogBody, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";

type Styled<T extends ElementType> = Omit<ComponentProps<T>, "className"> & { className?: string };

const contentVariants = cva(
  [
    "relative flex flex-col gap-stack-md border-border bg-popover py-inset-card text-popover-foreground shadow-modal",
    "transition-overlay duration-slow data-ending-style:duration-normal",
    "outline-none focus-visible:-outline-offset-2 focus-visible:outline-focus focus-visible:outline-ring focus-visible:outline-solid",
    // A dialog on top of this one has no backdrop of its own.
    "data-nested-dialog-open:after:absolute data-nested-dialog-open:after:inset-0 data-nested-dialog-open:after:bg-scrim",
  ],
  {
    variants: {
      side: {
        start: [
          "me-auto h-full w-[calc(100%-var(--spacing-gutter)*2)] max-w-form rounded-e-overlay border-e-thin after:rounded-e-overlay",
          "data-starting-style:-translate-x-full rtl:data-starting-style:translate-x-full",
          "data-ending-style:-translate-x-full rtl:data-ending-style:translate-x-full",
        ],
        end: [
          "ms-auto h-full w-[calc(100%-var(--spacing-gutter)*2)] max-w-form rounded-s-overlay border-s-thin after:rounded-s-overlay",
          "data-starting-style:translate-x-full rtl:data-starting-style:-translate-x-full",
          "data-ending-style:translate-x-full rtl:data-ending-style:-translate-x-full",
        ],
        top: [
          "mb-auto max-h-[calc(100%-var(--spacing-gutter)*2)] w-full rounded-b-overlay border-b-thin after:rounded-b-overlay",
          "data-starting-style:-translate-y-full data-ending-style:-translate-y-full",
        ],
        bottom: [
          "mt-auto max-h-[calc(100%-var(--spacing-gutter)*2)] w-full rounded-t-overlay border-t-thin after:rounded-t-overlay",
          "data-starting-style:translate-y-full data-ending-style:translate-y-full",
        ],
      },
    },
    defaultVariants: { side: "end" },
  },
);

export function Sheet<TPayload>({ onOpenChange, ...props }: BaseDialog.Root.Props<TPayload>) {
  return (
    <BaseDialog.Root
      {...props}
      onOpenChange={(open, details) => (closedAnother(details.event) ? details.cancel() : onOpenChange?.(open, details))}
    />
  );
}

export function SheetTrigger(props: ComponentProps<typeof BaseDialog.Trigger>) {
  return <BaseDialog.Trigger data-slot="sheet-trigger" {...props} />;
}

export function SheetClose(props: ComponentProps<typeof BaseDialog.Close>) {
  return <BaseDialog.Close {...props} />;
}

export type SheetContentProps = Styled<typeof BaseDialog.Popup> & VariantProps<typeof contentVariants> & { closeLabel?: string };

export function SheetContent({ side, closeLabel = "Close", className, children, ...props }: SheetContentProps) {
  return (
    // The layer is on the portal, so a menu opened from the sheet lands on top of it.
    <BaseDialog.Portal container={popupHome} className="relative z-modal">
      <BaseDialog.Backdrop
        data-slot="sheet-backdrop"
        className="fixed inset-0 bg-scrim transition-overlay duration-slow data-starting-style:opacity-0 data-ending-style:opacity-0 data-ending-style:duration-normal"
      />
      {/* Clip, not hidden: focus would scroll a hidden box to the sheet before it has slid in. */}
      <BaseDialog.Viewport className="fixed inset-0 flex overflow-clip">
        <BaseDialog.Popup data-slot="sheet" className={cn(contentVariants({ side }), className)} {...props}>
          {children}
          {/* Last, so focus starts on the content. */}
          <BaseDialog.Close
            data-slot="sheet-close"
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

export function SheetHeader(props: ComponentProps<typeof DialogHeader>) {
  return <DialogHeader data-slot="sheet-header" {...props} />;
}

export function SheetTitle(props: ComponentProps<typeof DialogTitle>) {
  return <DialogTitle data-slot="sheet-title" {...props} />;
}

export function SheetDescription(props: ComponentProps<typeof DialogDescription>) {
  return <DialogDescription data-slot="sheet-description" {...props} />;
}

/** Scrolls when the content is long, and keeps the footer at the bottom. */
export function SheetBody(props: ComponentProps<typeof DialogBody>) {
  return <DialogBody data-slot="sheet-body" {...props} />;
}

export function SheetFooter(props: ComponentProps<typeof DialogFooter>) {
  return <DialogFooter data-slot="sheet-footer" {...props} />;
}
