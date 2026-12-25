import type { MDXComponents } from "mdx/types";
import type { ComponentProps } from "react";
import { cn } from "@/lib/trueline";
import { CodeBlock } from "./code-block";
import "./docs.css";

const focus =
  "rounded-sm outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid";

function heading(Tag: "h2" | "h3", look: string) {
  return function Heading({ id, children, className, ...props }: ComponentProps<"h2">) {
    return (
      <Tag id={id} className={cn("group scroll-mt-8 text-balance", look, className)} {...props}>
        <a href={`#${id}`} className={cn("no-underline", focus)}>
          {children}
        </a>
      </Tag>
    );
  };
}

/** A class that is one of the site's own colours. Text styles and widths start with the same words. */
const COLOUR =
  /^(?:bg|text|border|outline)-((?:accent|background|border|card|chart|danger|destructive|field|foreground|ghost|info|input|inverse|link|marker|muted|popover|primary|ring|scrim|secondary|selected|selection|sidebar|success|warning)(?:-[a-z]+)*(?:-\d)?)$/;

/** In a table, the name of a colour has the colour beside it, as it is in the theme people look at. */
function InlineCode({ className, children, ...props }: ComponentProps<"code">) {
  // A name breaks badly in a narrow column, and the table can scroll. A command may still break at its spaces.
  const name = typeof children === "string" && !/\s/.test(children) && children.length < 40;
  const colour = typeof children === "string" && children.match(COLOUR)?.[1];
  return (
    <>
      {colour && (
        <span
          aria-hidden
          className="me-2 hidden size-icon-md rounded-sm border border-thin border-border-strong align-[-0.2em] [td_&]:inline-block"
          style={{ background: `var(--${colour})` }}
        />
      )}
      <code className={cn("code-inline rounded-sm bg-muted px-1 py-0.5 wrap-break-word", name && "[td_&]:whitespace-nowrap", className)} {...props}>
        {children}
      </code>
    </>
  );
}

const components: MDXComponents = {
  h2: heading("h2", "mt-14 border-t-thin border-border pt-6 text-title-md first:mt-0 first:border-0 first:pt-0"),
  h3: heading("h3", "mt-8 text-heading-md"),
  p: ({ className, ...props }) => <p className={cn("mt-4 max-w-reading text-pretty text-body-md", className)} {...props} />,
  a: ({ className, ...props }) => (
    <a className={cn("font-medium text-link underline decoration-border-strong underline-offset-4 hover:decoration-current", focus, className)} {...props} />
  ),
  ul: ({ className, ...props }) => <ul className={cn("mt-4 flex max-w-reading list-disc flex-col gap-2 ps-5 marker:text-muted-foreground", className)} {...props} />,
  ol: ({ className, ...props }) => <ol className={cn("mt-4 flex max-w-reading list-decimal flex-col gap-2 ps-5 marker:text-muted-foreground", className)} {...props} />,
  li: ({ className, ...props }) => <li className={cn("text-body-md [&>p:first-child]:mt-0", className)} {...props} />,
  strong: ({ className, ...props }) => <strong className={cn("font-semibold", className)} {...props} />,
  blockquote: ({ className, ...props }) => (
    <blockquote className={cn("mt-6 max-w-reading rounded-card bg-muted px-inset-card py-inset-md [&>p:first-child]:mt-0", className)} {...props} />
  ),
  hr: ({ className, ...props }) => <hr className={cn("mt-10 border-border", className)} {...props} />,
  // Wide tables scroll by themselves. Focusable, so the keyboard can scroll them too.
  table: ({ className, ...props }) => (
    <div role="region" aria-label="Table" tabIndex={0} className={cn("docs-scroll mt-6 overflow-x-auto [--ground:var(--background)]", focus)}>
      <table className={cn("w-full border-collapse text-start text-body-sm", className)} {...props} />
    </div>
  ),
  th: ({ className, ...props }) => (
    <th className={cn("border-b-thick border-foreground py-2 pe-6 text-start align-bottom text-label-md", className)} {...props} />
  ),
  td: ({ className, ...props }) => <td className={cn("border-b-thin border-border py-3 pe-6 align-top", className)} {...props} />,
  code: InlineCode,
  pre: ({ children, ...props }) => <CodeBlock {...props}>{children}</CodeBlock>,
};

export function useMDXComponents(): MDXComponents {
  return components;
}
