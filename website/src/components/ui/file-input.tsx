"use client";

import { Field } from "@base-ui/react/field";
import { type VariantProps, cva } from "class-variance-authority";
import { CircleAlert, FileText, Upload, X } from "lucide-react";
import { type ComponentProps, type DragEvent, type ReactNode, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { cn } from "@/lib/trueline";
import { Button, buttonVariants } from "@/components/ui/button";

const useBeforePaint = typeof window === "undefined" ? useEffect : useLayoutEffect;

const box = [
  "group/box relative rounded-control border border-thin border-input bg-field transition-control has-aria-invalid:border-danger data-disabled:cursor-not-allowed data-disabled:border-border",
  "data-over:border-primary-border data-over:border-solid data-over:bg-selected data-over:text-selected-foreground",
  "outline-none has-[input:focus-visible]:outline-focus has-[input:focus-visible]:outline-offset-0 has-[input:focus-visible]:outline-ring has-[input:focus-visible]:outline-solid",
];

const rowVariants = cva(
  [...box, "flex w-full items-center gap-inline-sm font-regular text-foreground pointer-coarse:min-h-target-touch pointer-coarse:text-label-lg"],
  {
    variants: {
      size: {
        sm: "h-control-sm ps-inset-sm text-label-sm",
        md: "h-control-md ps-inset-md text-label-md",
        lg: "h-control-lg ps-inset-lg text-label-lg",
      },
    },
    defaultVariants: { size: "md" },
  },
);

const muted = "text-muted-foreground group-data-over/box:text-selected-foreground";

/** The pointer is over the input that covers the box, so the button follows the box. */
const triggerStates =
  "group-not-data-disabled/box:group-hover/box:bg-secondary-hover group-not-data-disabled/box:group-hover/box:text-secondary-hover-foreground " +
  "group-not-data-disabled/box:group-active/box:bg-secondary-pressed group-not-data-disabled/box:group-active/box:text-secondary-hover-foreground group-data-disabled/box:opacity-disabled";

const triggerInset = { sm: "px-inset-sm", md: "px-inset-md", lg: "px-inset-lg" };

const same = (a: File, b?: File) => a.name === b?.name && a.size === b.size && a.lastModified === b.lastModified;

/** Puts words into a text: "{name} added". */
const fill = (text: string, words: Record<string, string>) => text.replace(/\{(\w+)\}/g, (all, word) => words[word] ?? all);

function formatSize(bytes: number, locale?: string) {
  const units = ["byte", "kilobyte", "megabyte", "gigabyte"];
  let step = 0;
  let size = bytes;
  // A size that would be rounded up to 1,024 goes to the next unit.
  while (Math.round(size) >= 1024 && step < units.length - 1) {
    size /= 1024;
    step += 1;
  }
  return new Intl.NumberFormat(locale, {
    style: "unit",
    unit: units[step],
    unitDisplay: step === 0 ? "long" : "short",
    maximumFractionDigits: step > 1 ? 1 : 0,
  }).format(size);
}

const rules = (accept = "") => accept.toLowerCase().split(",").map((rule) => rule.trim()).filter(Boolean);

function isAllowed(file: File, accept?: string) {
  const list = rules(accept);
  const name = file.name.toLowerCase();
  const type = file.type.toLowerCase();
  return (
    list.length === 0 ||
    list.some((rule) => {
      if (rule.startsWith(".")) return name.endsWith(rule);
      if (rule.endsWith("/*")) return rule === "*/*" || type.startsWith(rule.slice(0, -1));
      return type === rule;
    })
  );
}

/** "image/*,.pdf" becomes "image or PDF". */
function namesOfKinds(accept?: string, locale?: string) {
  const names = rules(accept).map((rule) =>
    rule.endsWith("/*") ? rule.slice(0, -2) : rule.replace(/^\.|^.*\//, "").replace(/\+.*$/, "").toUpperCase(),
  );
  return new Intl.ListFormat(locale, { type: "disjunction" }).format(new Set(names));
}

/** A picture of an image, or an icon for other files and for images the browser cannot show. */
function Preview({ file, className }: { file: File; className?: string }) {
  const [url, setUrl] = useState<string>();
  useEffect(() => {
    if (!file.type.startsWith("image/")) return;
    const next = URL.createObjectURL(file);
    setUrl(next);
    return () => {
      URL.revokeObjectURL(next);
      setUrl(undefined);
    };
  }, [file]);
  return (
    <span aria-hidden data-slot="file-input-preview" className={cn(previewBox, className)}>
      {url ? <img src={url} alt="" onError={() => setUrl(undefined)} /> : <FileText className="size-icon-md" />}
    </span>
  );
}

const previewBox =
  "grid shrink-0 place-items-center overflow-hidden rounded-[calc(var(--radius-control)-var(--spacing))] bg-muted text-muted-foreground [&_img]:size-full [&_img]:object-cover";

export type FileInputProps = Omit<
  ComponentProps<typeof Field.Control>,
  "className" | "defaultValue" | "onValueChange" | "render" | "size" | "type" | "value"
> &
  VariantProps<typeof rowVariants> & {
    variant?: "area" | "compact";
    /** The chosen files. Leave it out to let the component remember them. */
    value?: File[];
    onValueChange?: (files: File[]) => void;
    /** Kinds of files that are allowed, as in HTML: `image/*,.pdf`. */
    accept?: string;
    multiple?: boolean;
    /** Largest size of one file, in bytes. */
    maxSize?: number;
    /** Which files are allowed. Shown with the button and read as part of the description. */
    hint?: ReactNode;
    /** Stands before the text while nothing is chosen, such as the photo people have now. */
    preview?: ReactNode;
    chooseLabel?: string;
    /** Used instead of `chooseLabel` when one file is allowed and there is one. */
    replaceLabel?: string;
    dropLabel?: string;
    /** Compact only, while nothing is chosen. */
    emptyLabel?: string;
    /** Compact only, with `multiple`. `{count}` is the number of files. */
    chosenLabel?: string;
    /** Read before the name of the file. */
    removeLabel?: string;
    /** Announced. `{name}` is one or several files. */
    addedLabel?: string;
    /** Announced. */
    removedLabel?: string;
    /** `{name}` is the file and `{max}` the largest size. */
    tooLargeMessage?: string;
    /** `{name}` is the file and `{kinds}` what is allowed. */
    wrongKindMessage?: string;
    /** What to call the allowed kinds in the message. Made from `accept` when it is left out. */
    kinds?: string;
    /** For sizes and lists, such as `nb-NO`. The browser's own when it is left out. */
    locale?: string;
    className?: string;
  };

/**
 * Remembers and checks files, but does not send them. Read them from `onValueChange`, or from
 * `FormData` when it has a name. Other props go to the input.
 */
export function FileInput({
  variant = "area",
  size,
  value,
  onValueChange,
  onChange,
  accept,
  multiple = false,
  maxSize,
  hint,
  preview,
  chooseLabel = multiple ? "Choose files" : "Choose file",
  replaceLabel = "Replace file",
  dropLabel = multiple ? "or drop them here" : "or drop it here",
  emptyLabel = multiple ? "No files chosen" : "No file chosen",
  chosenLabel = "{count} chosen",
  removeLabel = "Remove",
  addedLabel = "{name} added",
  removedLabel = "{name} removed",
  tooLargeMessage = "{name} is too large. The largest size is {max}.",
  wrongKindMessage = "{name} cannot be used here. Allowed: {kinds}.",
  kinds,
  locale,
  "aria-label": label,
  className,
  ...props
}: FileInputProps) {
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  const own = useRef(false);
  const [remembered, setRemembered] = useState<File[]>([]);
  const [refused, setRefused] = useState<string[]>([]);
  const [status, setStatus] = useState({ text: "", count: 0 });
  const [over, setOver] = useState(false);
  const files = value ?? remembered;

  const getInput = () => root.current?.querySelector<HTMLInputElement>("input[type=file]") ?? null;

  /** The input holds the same files as the list, so forms and `required` work as usual. */
  function write(next: File[]) {
    const input = getInput();
    const current = [...(input?.files ?? [])];
    if (!input || (current.length === next.length && current.every((file, index) => same(file, next[index])))) return;
    const transfer = new DataTransfer();
    for (const file of next) transfer.items.add(file);
    input.files = transfer.files;
  }

  // Runs every time, because an app may refuse a change by keeping its value as it was.
  useBeforePaint(() => write(files));

  function change(next: File[], messages: string[], text: string) {
    write(next);
    setRefused(messages);
    setStatus(({ count }) => ({ text: [...messages, text].filter(Boolean).join(" "), count: count + 1 }));
    if (next.length === files.length && next.every((file, index) => file === files[index])) return;
    setRemembered(next);
    onValueChange?.(next);
  }

  function add(picked: File[]) {
    const messages: string[] = [];
    const allowed = (multiple ? picked : picked.slice(0, 1)).filter((file) => {
      if (!isAllowed(file, accept)) {
        messages.push(fill(wrongKindMessage, { name: file.name, kinds: kinds ?? namesOfKinds(accept, locale) }));
        return false;
      }
      if (maxSize && file.size > maxSize) {
        messages.push(fill(tooLargeMessage, { name: file.name, max: formatSize(maxSize, locale) }));
        return false;
      }
      return true;
    });
    const added = multiple ? allowed.filter((file, index) => ![...files, ...allowed.slice(0, index)].some((other) => same(file, other))) : allowed;
    const names = new Intl.ListFormat(locale).format(added.map((file) => file.name));
    change(multiple ? [...files, ...added] : added.length > 0 ? added : files, messages, names && fill(addedLabel, { name: names }));
  }

  /** Tells the field and the form about a change that did not come from the input itself. */
  function notify() {
    own.current = true;
    getInput()?.dispatchEvent(new Event("change", { bubbles: true }));
    own.current = false;
  }

  function remove(file: File) {
    const buttons = [...(root.current?.querySelectorAll<HTMLElement>("[data-slot=file-input-remove]") ?? [])];
    const index = files.indexOf(file);
    (buttons[index + 1] ?? buttons[index - 1] ?? getInput())?.focus();
    change(files.filter((other) => other !== file), [], fill(removedLabel, { name: file.name }));
    notify();
  }

  const reset = useRef(() => {});
  useBeforePaint(() => {
    reset.current = () => {
      setRefused([]);
      setRemembered([]);
      if (files.length > 0) onValueChange?.([]);
    };
  });
  useEffect(() => {
    const form = getInput()?.form;
    const onReset = () => reset.current();
    form?.addEventListener("reset", onReset);
    return () => form?.removeEventListener("reset", onReset);
  }, []);

  const [single] = multiple ? [] : files;
  const listed = variant === "area" || multiple ? files : [];

  return (
    <Field.Control
      type="file"
      accept={accept}
      multiple={multiple}
      aria-label={label}
      onChange={(event) => {
        if (!own.current) add([...((event.currentTarget as HTMLInputElement).files ?? [])]);
        onChange?.(event);
      }}
      {...props}
      render={(control, { disabled }) => {
        const input = control as ComponentProps<"input">;
        const name = input["aria-labelledby"] ?? (label && input.id);
        const drop = (event: DragEvent) => {
          if (!event.dataTransfer.types.includes("Files")) return false;
          // Also when it is disabled, or the browser would leave the page and open the file.
          event.preventDefault();
          if (disabled) event.dataTransfer.dropEffect = "none";
          return !disabled;
        };
        const removeButton = (file: File, nameId: string, look = "") => (
          <Button
            variant="ghost"
            size="sm"
            iconOnly
            id={`${nameId}-remove`}
            data-slot="file-input-remove"
            aria-label={removeLabel}
            // "Remove" and the name of the file.
            aria-labelledby={`${nameId}-remove ${nameId}`}
            disabled={disabled}
            className={look}
            onClick={() => remove(file)}
          >
            <X aria-hidden />
          </Button>
        );
        const trigger = single ? replaceLabel : chooseLabel;
        const hintText = hint && (
          <span id={`${id}-hint`} data-slot="file-input-hint" className={cn("text-body-sm", muted)}>
            {hint}
          </span>
        );
        const current = preview && !files.length && (
          <span aria-hidden data-slot="file-input-preview" className={cn(previewBox, variant === "area" ? "size-control-lg" : "size-target-min")}>
            {preview}
          </span>
        );

        return (
          <div
            ref={root}
            data-slot="file-input"
            className={cn("@container flex w-full min-w-0 flex-col gap-stack-sm", className)}
          >
            <div
              data-slot={variant === "area" ? "file-input-area" : "file-input-row"}
              data-over={over ? "" : undefined}
              data-disabled={disabled ? "" : undefined}
              className={
                variant === "area"
                  ? cn(box, "flex flex-col items-center gap-stack-sm border-dashed p-inset-card text-center")
                  : cn(rowVariants({ size }))
              }
              onDragEnter={(event) => setOver(drop(event))}
              onDragOver={drop}
              onDragLeave={(event) => {
                if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(false);
              }}
              onDrop={(event) => {
                setOver(false);
                if (!drop(event)) return;
                add([...event.dataTransfer.files]);
                notify();
              }}
            >
              {variant === "area" ? (
                <>
                  {current}
                  <span className="flex flex-wrap items-center justify-center gap-x-inline-md gap-y-stack-sm">
                    <span
                      id={`${id}-trigger`}
                      data-slot="file-input-trigger"
                      className={cn(buttonVariants({ variant: "secondary", size }), triggerStates)}
                    >
                      <Upload aria-hidden />
                      {trigger}
                    </span>
                    <span data-slot="file-input-drop-text" className={cn("text-body-sm group-data-disabled/box:hidden pointer-coarse:hidden", muted)}>
                      {dropLabel}
                    </span>
                  </span>
                  {hintText}
                </>
              ) : (
                <>
                  {single ? <Preview file={single} className="size-target-min" /> : current}
                  {single ? (
                    <>
                      <span id={`${id}-single`} data-slot="file-input-name" className="min-w-0 truncate">
                        <bdi>{single.name}</bdi>
                      </span>
                      <span data-slot="file-input-size" className={cn("shrink-0 text-caption-md tabular-nums @max-sm:hidden", muted)}>
                        <bdi>{formatSize(single.size, locale)}</bdi>
                      </span>
                    </>
                  ) : files.length > 0 ? (
                    <span className="min-w-0 truncate">{fill(chosenLabel, { count: String(files.length) })}</span>
                  ) : (
                    <span data-slot="file-input-placeholder" className={cn("min-w-0 truncate", muted)}>
                      {emptyLabel}
                    </span>
                  )}
                  <span className="ms-auto flex shrink-0 items-center self-stretch">
                    {single && removeButton(single, `${id}-single`, "relative z-1 h-full rounded-none focus-visible:-outline-offset-2")}
                    <span
                      id={`${id}-trigger`}
                      data-slot="file-input-trigger"
                      className={cn(
                        "flex items-center self-stretch rounded-e-[calc(var(--radius-control)-var(--border-width-thin))] border-s-thin border-border bg-secondary text-secondary-foreground transition-control",
                        triggerInset[size ?? "md"],
                        triggerStates,
                      )}
                    >
                      {trigger}
                    </span>
                  </span>
                </>
              )}
              {/* Covers the box, so all of it can be pressed. Its own text cannot be translated, so it is not seen. */}
              <input
                {...input}
                title={input.title ?? ""}
                aria-labelledby={name && `${name} ${id}-trigger`}
                aria-describedby={
                  [input["aria-describedby"], hint && `${id}-hint`, refused.length > 0 && `${id}-message`].filter(Boolean).join(" ") || undefined
                }
                className="absolute inset-0 size-full cursor-pointer opacity-0 file:cursor-pointer disabled:pointer-events-none"
              />
            </div>

            {variant === "compact" && hintText}

            {refused.length > 0 && (
              <div id={`${id}-message`} data-slot="file-input-message" className="flex flex-col gap-1 text-body-sm text-danger-subtle-foreground">
                {refused.map((message) => (
                  <div key={message} className="flex items-start gap-inline-sm">
                    <CircleAlert aria-hidden data-slot="file-input-message-icon" className="h-lh w-icon-md shrink-0" />
                    <span className="min-w-0 wrap-anywhere">{message}</span>
                  </div>
                ))}
              </div>
            )}

            {listed.length > 0 && (
              // Safari does not call it a list without the role when it has no bullets.
              <ul role="list" data-slot="file-input-list" className="flex flex-col gap-stack-sm">
                {listed.map((file, index) => (
                  <li
                    key={`${file.name}-${file.size}-${file.lastModified}`}
                    data-slot="file-input-item"
                    className="flex items-center gap-inline-md rounded-control border border-thin border-border bg-field p-2"
                  >
                    <Preview file={file} className="size-control-md" />
                    <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <span id={`${id}-${index}`} data-slot="file-input-name" className="text-label-md text-foreground wrap-anywhere">
                        <bdi>{file.name}</bdi>
                      </span>
                      <span data-slot="file-input-size" className="text-caption-md text-muted-foreground tabular-nums">
                        <bdi>{formatSize(file.size, locale)}</bdi>
                      </span>
                    </span>
                    {removeButton(file, `${id}-${index}`)}
                  </li>
                ))}
              </ul>
            )}

            <div role="status" data-slot="file-input-status" className="sr-only">
              {/* A new element each time, so the same text is said again. */}
              <span key={status.count}>{status.text}</span>
            </div>
          </div>
        );
      }}
    />
  );
}
