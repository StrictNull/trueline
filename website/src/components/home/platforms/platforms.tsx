"use client";

import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Invite } from "./invite";
import "./platforms.css";

const pictures = import.meta.glob<string>("./shots/*.png", { eager: true, query: "?url", import: "default" });

/** In this order on the page. The code is how each of them asks for the colour of the main button. */
const PLATFORMS = [
  { id: "compose", name: "Compose", code: "Trueline.color.action.primary.bg" },
  { id: "swing", name: "Java Swing", code: 'UIManager.getColor("Trueline.color.action.primary.bg")' },
  { id: "flutter", name: "Flutter", code: "context.trueline.color.action.primary.bg" },
  { id: "javafx", name: "JavaFX", code: "-trueline-color-action-primary-bg" },
  { id: "web", name: "React and Tailwind", code: "bg-primary" },
  { id: "swiftui", name: "SwiftUI", code: "Trueline.color.action.primary.bg" },
];

/** Six times the same dialog. Five are pictures of native apps, and the visitor finds the one that is a page. */
export function Platforms() {
  const [open, setOpen] = useState<string[]>([]);
  const found = open.includes("web");
  const wrong = open.filter((id) => id !== "web").length;

  return (
    <section className="py-section">
      <div className="mx-auto max-w-wide px-gutter">
        <div className="grid gap-x-16 gap-y-stack-lg lg:grid-cols-[1.35fr_1fr]">
          <h2 className="max-w-[15ch] text-balance text-display-md">One of these is a web page</h2>
          <div className="flex flex-col justify-end gap-stack-md">
            <p className="max-w-reading text-pretty text-body-lg text-muted-foreground">
              The other five are untouched pictures, drawn by SwiftUI, Compose, Flutter, JavaFX and Swing. All six read the tokens of this
              website. Which one is live?
            </p>
            <p role="status" className="min-h-6 text-label-md">
              {found
                ? wrong === 0
                  ? "Found it at once. Go ahead, type in it."
                  : "That is the one. Go ahead, type in it."
                : wrong > 0 && "Not that one. It is a picture."}
            </p>
          </div>
        </div>
        <ul className="mt-12 grid gap-px overflow-hidden rounded-card border border-thin border-border bg-border md:grid-cols-2 lg:grid-cols-3">
          {PLATFORMS.map((platform, i) => (
            <Tile
              key={platform.id}
              platform={platform}
              number={i + 1}
              answer={found || open.includes(platform.id)}
              live={found && platform.id === "web"}
              onGuess={() => setOpen([...open, platform.id])}
            />
          ))}
        </ul>
      </div>
    </section>
  );
}

type TileProps = { platform: (typeof PLATFORMS)[number]; number: number; answer: boolean; live: boolean; onGuess: () => void };

function Tile({ platform, number, answer, live, onGuess }: TileProps) {
  return (
    <li className="flex min-w-0 flex-col bg-background">
      <div className="grid justify-center overflow-hidden">
        {platform.id === "web" ? (
          <div inert={!live} className="platform-screen grid place-items-center">
            <Invite />
          </div>
        ) : (
          (["light", "dark"] as const).map((theme) => (
            <img
              key={theme}
              src={pictures[`./shots/${platform.id}-${theme}.png`]}
              alt={answer ? `The dialog in ${platform.name}` : `Dialog ${number}`}
              width={480}
              height={400}
              loading="lazy"
              className={`platform-screen max-w-none ${theme === "light" ? "dark:hidden" : "hidden dark:block"}`}
            />
          ))
        )}
      </div>
      <div className="flex min-h-20 flex-col items-center justify-center px-gutter pb-6">
        {answer ? (
          <>
            <p className="text-label-lg">{platform.name}</p>
            <code className="mt-1 max-w-full break-words text-center font-mono text-caption-md text-muted-foreground">{platform.code}</code>
          </>
        ) : (
          <Button variant="secondary" size="sm" aria-label={`This one, dialog ${number}`} onClick={onGuess}>
            This one
          </Button>
        )}
      </div>
    </li>
  );
}
