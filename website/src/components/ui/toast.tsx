"use client";

import { Toast as BaseToast } from "@base-ui/react/toast";
import { cva } from "class-variance-authority";
import { CircleCheck, CircleX, Info, TriangleAlert, X } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/trueline";
import { Button } from "@/components/ui/button";

const icons = { info: Info, success: CircleCheck, warning: TriangleAlert, danger: CircleX };

type Status = keyof typeof icons;

const iconVariants = cva("flex h-control-sm shrink-0 items-center pointer-coarse:h-target-touch [&_svg]:size-icon-md", {
  variants: {
    status: {
      info: "text-info-subtle-foreground",
      success: "text-success-subtle-foreground",
      warning: "text-warning-subtle-foreground",
      danger: "text-danger-subtle-foreground",
    },
  },
});

const manager = BaseToast.createToastManager();

export type ToastOptions = {
  /** Showing a toast with the same id again replaces it. */
  id?: string;
  status?: Status;
  title: ReactNode;
  description?: ReactNode;
  action?: { label: ReactNode; onPress: () => void };
  /** In milliseconds. 0 keeps it until it is closed. */
  timeout?: number;
};

/** Works from anywhere, as long as the page has a `Toaster`. */
export function toast({ id, status = "info", title, description, action, timeout }: ToastOptions) {
  const shown = manager.add({
    id,
    type: status,
    title,
    description,
    // Nobody should have to race a clock to press a button or to read what went wrong.
    timeout: timeout ?? (action || status === "danger" ? 0 : 8000),
    actionProps: action && {
      children: action.label,
      onClick: () => {
        action.onPress();
        manager.close(shown);
      },
    },
  });
  return shown;
}

export type ToasterProps = { label?: string; closeLabel?: string; className?: string };

/** Once per app, near the root. F6 moves focus to the toasts and back. */
export function Toaster({ label = "Notifications", closeLabel = "Close", className }: ToasterProps) {
  return (
    <BaseToast.Provider toastManager={manager}>
      <BaseToast.Portal>
        <BaseToast.Viewport
          data-slot="toast-region"
          aria-label={label}
          className={cn("fixed inset-x-4 bottom-4 z-toast sm:start-auto sm:end-gutter sm:bottom-gutter sm:w-96", className)}
        >
          <Toasts closeLabel={closeLabel} />
        </BaseToast.Viewport>
      </BaseToast.Portal>
    </BaseToast.Provider>
  );
}

function Toasts({ closeLabel }: { closeLabel: string }) {
  return BaseToast.useToastManager().toasts.map((item) => {
    const status = item.type as Status;
    const Icon = icons[status];
    return (
      <BaseToast.Root
        key={item.id}
        toast={item}
        swipeDirection="down"
        data-slot="toast"
        className={cn(
          "absolute inset-x-0 bottom-0 rounded-overlay border border-thin border-border bg-popover text-popover-foreground shadow-overlay",
          // Newest at the bottom, the others above it.
          "translate-y-[calc(var(--toast-swipe-movement-y)-var(--toast-offset-y)-var(--toast-index)*var(--spacing-inline-md))]",
          // Fills the gap, so the pointer can cross it without starting the clock again.
          "after:absolute after:inset-x-0 after:top-full after:h-inline-md",
          "transition-overlay data-starting-style:translate-y-full data-starting-style:opacity-0",
          "data-ending-style:scale-95 data-ending-style:opacity-0 data-ending-style:duration-fast data-limited:opacity-0",
          "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid",
        )}
      >
        <BaseToast.Content className="flex items-start gap-inline-sm py-inset-sm ps-inset-md pe-inset-sm">
          <span data-slot="toast-icon" className={iconVariants({ status })}>
            <Icon aria-hidden />
          </span>
          <div className="flex min-w-0 flex-1 flex-wrap items-start gap-inline-sm">
            <div className="min-w-32 flex-1 wrap-break-word">
              {/* Centres the first line on the buttons. */}
              <BaseToast.Title
                data-slot="toast-title"
                className="mt-[calc((var(--spacing-control-sm)-1lh)/2)] text-label-md pointer-coarse:mt-[calc((var(--spacing-target-touch)-1lh)/2)]"
              />
              <BaseToast.Description data-slot="toast-description" className="mt-1 text-body-sm text-muted-foreground" />
            </div>
            <BaseToast.Action data-slot="toast-action" render={<Button variant="secondary" size="sm" />} />
          </div>
          <BaseToast.Close data-slot="toast-close" aria-label={closeLabel} render={<Button variant="ghost" size="sm" iconOnly />}>
            <X aria-hidden />
          </BaseToast.Close>
        </BaseToast.Content>
      </BaseToast.Root>
    );
  });
}
