"use client";

import { Field as BaseField } from "@base-ui/react/field";
import { type VariantProps, cva } from "class-variance-authority";
import { CircleAlert } from "lucide-react";
import type { ComponentProps, ReactElement, ReactNode } from "react";
import { cn } from "@/lib/trueline";

const fieldVariants = cva("flex w-full", {
  variants: {
    orientation: {
      vertical: "flex-col gap-stack-sm",
      horizontal: "items-start gap-inline-md",
    },
  },
  defaultVariants: { orientation: "vertical" },
});

export type FieldProps = Omit<ComponentProps<typeof BaseField.Root>, "className"> &
  VariantProps<typeof fieldVariants> & { className?: string };

/** Connects its label, description and error to the control inside it. */
export function Field({ orientation, className, ...props }: FieldProps) {
  return <BaseField.Root data-slot="field" className={cn(fieldVariants({ orientation }), className)} {...props} />;
}

export type FieldLabelProps = Omit<ComponentProps<typeof BaseField.Label>, "className"> & {
  /** A word after the label, such as "Optional" or "Required". */
  mark?: ReactNode;
  className?: string;
};

// Has no colour of its own, so it stays readable on a card or a menu.
export function FieldLabel({ mark, className, children, ...props }: FieldLabelProps) {
  return (
    <BaseField.Label
      data-slot="field-label"
      className={cn("flex max-w-full items-baseline gap-inline-sm self-start text-label-md data-disabled:opacity-disabled", className)}
      onClick={(event) => {
        // Moves to a select without opening it, as the label of a native select does.
        const { control } = event.currentTarget;
        if (control instanceof HTMLButtonElement) {
          event.preventDefault();
          control.focus();
        }
      }}
      {...props}
    >
      {children}
      {mark && (
        <span data-slot="field-mark" className="text-caption-md text-muted-foreground">
          {mark}
        </span>
      )}
    </BaseField.Label>
  );
}

export type FieldDescriptionProps = Omit<ComponentProps<typeof BaseField.Description>, "className"> & { className?: string };

/** Stays readable when the field is disabled, because it often says why. */
export function FieldDescription({ className, ...props }: FieldDescriptionProps) {
  return <BaseField.Description data-slot="field-description" className={cn("text-body-sm text-muted-foreground", className)} {...props} />;
}

export type FieldErrorProps = Omit<ComponentProps<typeof BaseField.Error>, "className" | "render"> & { className?: string };

/**
 * Shown when the control is invalid. Without children it shows the message from `validate` or the form. Put `Form` from
 * `@base-ui/react/form` around the fields: in a plain `<form>` the browser shows a message of its own, and this stays empty.
 */
export function FieldError({ className, ...props }: FieldErrorProps) {
  return (
    <BaseField.Error
      data-slot="field-error"
      className={cn(
        "flex items-start gap-inline-sm text-body-sm text-danger-subtle-foreground",
        "transition-overlay data-ending-style:opacity-0 data-starting-style:opacity-0",
        className,
      )}
      render={({ children, ...error }) => (
        <div {...error}>
          {/* As tall as one line, so it stays level with the first line of a long message. */}
          <CircleAlert aria-hidden data-slot="field-error-icon" className="h-lh w-icon-md shrink-0" />
          <div className="min-w-0">{children}</div>
        </div>
      )}
      {...props}
    />
  );
}

export type FieldControlProps = Omit<ComponentProps<typeof BaseField.Control>, "className" | "render"> & {
  /** The control as it is without a field, such as `<Input type="email" />`. It has to pass its props on, `ref` too. */
  render: ReactElement<ComponentProps<"input">>;
};

/** Around a control from elsewhere, so that the label, the description and the error belong to it. */
export function FieldControl({ render, ...props }: FieldControlProps) {
  // The field works with these too. A press on the label goes to the `id`, for one.
  const { id, name, value, disabled } = render.props;
  return <BaseField.Control id={id} name={name} value={value} disabled={disabled} {...props} render={render} />;
}

export type FieldTextProps = ComponentProps<"div">;

/** Label, description and error stacked beside a checkbox, radio button or switch. */
export function FieldText({ className, ...props }: FieldTextProps) {
  return <div data-slot="field-text" className={cn("flex min-w-0 flex-1 flex-col gap-1", className)} {...props} />;
}

export type FieldItemProps = Omit<ComponentProps<typeof BaseField.Item>, "className"> & { className?: string };

/** One choice in a group, with a label of its own. */
export function FieldItem({ className, ...props }: FieldItemProps) {
  return (
    <BaseField.Item
      data-slot="field-item"
      className={cn("flex items-start gap-inline-md **:data-[slot=field-label]:font-regular", className)}
      {...props}
    />
  );
}
