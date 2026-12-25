"use client";

import { AlertDialog as BaseAlertDialog } from "@base-ui/react/alert-dialog";
import { type ComponentProps, type ElementType, useRef } from "react";
import { closedAnother, cn, popupHome } from "@/lib/trueline";
import { Button } from "@/components/ui/button";

type Styled<T extends ElementType> = Omit<ComponentProps<T>, "className"> & { className?: string };

export function AlertDialog<TPayload>({ onOpenChange, ...props }: BaseAlertDialog.Root.Props<TPayload>) {
  return (
    <BaseAlertDialog.Root
      {...props}
      onOpenChange={(open, details) => (closedAnother(details.event) ? details.cancel() : onOpenChange?.(open, details))}
    />
  );
}

export function AlertDialogTrigger(props: ComponentProps<typeof BaseAlertDialog.Trigger>) {
  return <BaseAlertDialog.Trigger data-slot="alert-dialog-trigger" {...props} />;
}

export type AlertDialogContentProps = Styled<typeof BaseAlertDialog.Popup>;

export function AlertDialogContent({ className, ...props }: AlertDialogContentProps) {
  const popup = useRef<HTMLDivElement>(null);
  return (
    // The layer is on the portal, so a tooltip opened from the dialog lands on top of it.
    <BaseAlertDialog.Portal container={popupHome} className="relative z-modal">
      <BaseAlertDialog.Backdrop
        data-slot="alert-dialog-backdrop"
        className="fixed inset-0 bg-scrim transition-overlay data-starting-style:opacity-0 data-ending-style:opacity-0 data-ending-style:duration-fast"
      />
      <BaseAlertDialog.Viewport className="fixed inset-0 flex items-center justify-center p-4 sm:p-gutter">
        <BaseAlertDialog.Popup
          ref={popup}
          data-slot="alert-dialog"
          // The safe choice, whatever the order of the buttons is.
          initialFocus={() => popup.current?.querySelector<HTMLElement>("[data-slot=alert-dialog-cancel]") ?? null}
          className={cn(
            "flex max-h-full w-full max-w-form flex-col gap-stack-sm overflow-y-auto overscroll-contain p-inset-card",
            "rounded-overlay border border-thin border-border bg-popover text-popover-foreground shadow-modal",
            "transition-overlay data-starting-style:scale-95 data-starting-style:opacity-0",
            "data-ending-style:scale-95 data-ending-style:opacity-0 data-ending-style:duration-fast",
            "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
            className,
          )}
          {...props}
        />
      </BaseAlertDialog.Viewport>
    </BaseAlertDialog.Portal>
  );
}

export function AlertDialogTitle({ className, ...props }: Styled<typeof BaseAlertDialog.Title>) {
  return (
    <BaseAlertDialog.Title
      data-slot="alert-dialog-title"
      className={cn("text-title-md text-balance wrap-break-word", className)}
      {...props}
    />
  );
}

export function AlertDialogDescription({ className, ...props }: Styled<typeof BaseAlertDialog.Description>) {
  return (
    <BaseAlertDialog.Description
      data-slot="alert-dialog-description"
      className={cn("text-body-sm text-pretty text-muted-foreground", className)}
      {...props}
    />
  );
}

export function AlertDialogFooter({ className, ...props }: ComponentProps<"div">) {
  return (
    <div data-slot="alert-dialog-footer" className={cn("mt-stack-md flex flex-wrap items-center justify-end gap-inline-md", className)} {...props} />
  );
}

/** The safe choice. Closes without doing anything. */
export function AlertDialogCancel(props: ComponentProps<typeof BaseAlertDialog.Close>) {
  return <BaseAlertDialog.Close render={<Button variant="secondary" />} {...props} data-slot="alert-dialog-cancel" />;
}

/** Does it and closes. To wait for a server first, use a `Button` and control `open` yourself. */
export function AlertDialogAction(props: ComponentProps<typeof BaseAlertDialog.Close>) {
  return <BaseAlertDialog.Close data-slot="alert-dialog-action" render={<Button variant="danger" />} {...props} />;
}
