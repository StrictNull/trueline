"use client";

import { Link, useLocation } from "@tanstack/react-router";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Footer } from "@/components/site/footer";
import { Header } from "@/components/site/header";
import { cn } from "@/lib/trueline";
import { DOCS_NAV, type NavGroup, PAGES } from "./nav";

const focus =
  "outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid";
type Heading = { depth: 2 | 3; text: string; id: string };
type Props = { title: string; description: string; headings: Heading[]; children: ReactNode };

export function DocsPage({ title, description, headings, children }: Props) {
  const path = useLocation({ select: (l) => l.pathname.replace(/\/$/, "") });
  const at = PAGES.findIndex((p) => p.path === path);
  return (
    <DocsShell>
      <div className="grid min-w-0 gap-x-16 xl:grid-cols-[minmax(0,1fr)_14rem]">
        <article className="min-w-0 max-w-184 py-12">
          <h1 className="text-balance text-title-lg">{title}</h1>
          <p className="mt-3 max-w-reading text-pretty text-body-lg text-muted-foreground">{description}</p>
          <div className="mt-10">{children}</div>
          <nav aria-label="Next and previous page" className="mt-20 flex justify-between gap-gutter border-t-thick border-foreground pt-4">
            {PAGES[at - 1] && <Step label="Previous" page={PAGES[at - 1]!} />}
            {PAGES[at + 1] && <Step label="Next" page={PAGES[at + 1]!} end />}
          </nav>
        </article>
        <OnThisPage headings={headings} />
      </div>
    </DocsShell>
  );
}

function Step({ label, page, end }: { label: string; page: (typeof PAGES)[number]; end?: boolean }) {
  return (
    <a href={page.path} className={cn("group flex flex-col rounded-sm", focus, end && "ms-auto items-end")}>
      <span className="text-body-sm text-muted-foreground">{label}</span>
      <span className="text-heading-md underline-offset-4 group-hover:underline">{page.title}</span>
    </a>
  );
}

/** The frame around every page of the documentation, with the list of pages beside it. */
export function DocsShell({ nav = DOCS_NAV, children }: { nav?: NavGroup[]; children: ReactNode }) {
  const list = useRef<HTMLElement>(null);
  const path = useLocation({ select: (l) => l.pathname });
  useEffect(() => {
    // The list can be longer than the screen. Not `scrollIntoView`, which would move the page as well.
    const [box, page] = [list.current!, list.current!.querySelector('div > nav [aria-current="page"]')];
    const [around, at] = [box.getBoundingClientRect(), page?.getBoundingClientRect()];
    if (at && (at.top < around.top || at.bottom > around.bottom)) box.scrollTop += at.top - around.top - box.clientHeight / 2;
  }, [path]);
  return (
    <>
      <Header />
      <div className="mx-auto grid max-w-wide px-gutter lg:grid-cols-[15rem_minmax(0,1fr)] lg:gap-x-12">
        <aside ref={list} className="max-lg:border-b-thin max-lg:border-border max-lg:py-3 lg:sticky lg:top-14 lg:h-[calc(100svh-3.5rem)] lg:overflow-y-auto lg:py-12">
          <details className="group lg:hidden">
            <summary className={cn("cursor-pointer rounded-sm py-2 text-label-md", focus)}>All pages</summary>
            <Pages nav={nav} />
          </details>
          <div className="max-lg:hidden">
            <Pages nav={nav} />
          </div>
        </aside>
        <main id="content" className="min-w-0">
          {children}
        </main>
      </div>
      <Footer />
    </>
  );
}

function Pages({ nav }: { nav: NavGroup[] }) {
  return (
    <nav aria-label="Documentation" className="flex flex-col gap-stack-lg max-lg:py-stack-md">
      {nav.map((group) => (
        <div key={group.title} className="flex flex-col gap-2">
          <p className="text-heading-sm">{group.title}</p>
          <ul className="flex flex-col">
            {group.pages.map(([path, title]) => (
              <li key={path}>
                <Link
                  to={path}
                  activeOptions={{ exact: true }}
                  className={cn(
                    "flex min-h-target-min items-center rounded-sm py-1 text-body-sm text-muted-foreground transition-control hover:text-foreground",
                    "aria-[current=page]:font-semibold aria-[current=page]:text-link",
                    focus,
                  )}
                >
                  {title}
                </Link>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </nav>
  );
}

function OnThisPage({ headings }: { headings: Heading[] }) {
  const [current, setCurrent] = useState(headings[0]?.id);
  useEffect(() => {
    const watch = new IntersectionObserver(
      (entries) => {
        const seen = entries.filter((e) => e.isIntersecting).sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top)[0];
        if (seen) setCurrent(seen.target.id);
      },
      { rootMargin: "-80px 0px -65% 0px" },
    );
    for (const { id } of headings) {
      const element = document.getElementById(id);
      if (element) watch.observe(element);
    }
    return () => watch.disconnect();
  }, [headings]);
  if (headings.length < 2) return null;
  return (
    <nav aria-label="On this page" className="sticky top-14 hidden max-h-[calc(100svh-3.5rem)] self-start overflow-y-auto py-12 xl:block">
      <p className="text-heading-sm">On this page</p>
      <ul className="mt-2 flex flex-col border-s-thin border-border">
        {headings.map(({ id, text, depth }) => (
          <li key={id}>
            <a
              href={`#${id}`}
              aria-current={current === id ? "location" : undefined}
              className={cn(
                "-ms-px flex border-s-thick border-ghost-border py-1 ps-3 text-body-sm text-muted-foreground transition-control hover:text-foreground",
                "aria-[current=location]:border-link aria-[current=location]:text-foreground",
                depth === 3 && "ps-6",
                focus,
                // Inside the link, because the list cuts off what sticks out when it scrolls.
                "focus-visible:-outline-offset-2",
              )}
            >
              {text}
            </a>
          </li>
        ))}
      </ul>
    </nav>
  );
}
