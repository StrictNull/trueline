"use client";

import { type CSSProperties, Fragment, type ReactNode, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { cn } from "@/lib/trueline";
import "./contract.css";

/** Lines of the contract as they are written, and the token behind each one on the drawing. */
const LINES = [
  { id: "background", written: '"color.action.{variant}.bg"', token: "color.action.primary.bg" },
  { id: "height", written: '"size.control.{size}"', token: "size.control.lg" },
  { id: "padding", written: '"space.inset.{size}"', token: "space.inset.lg" },
  { id: "radius", written: "radius.control", token: "radius.control" },
  { id: "text", written: '"type.label.{size}"', token: "type.label.lg" },
  { id: "focus-ring", written: "color.focus.ring", token: "color.focus.ring" },
] as const;
type Line = (typeof LINES)[number]["id"];

const STATES = {
  rest: "",
  hover: "bg-primary-hover",
  focus: "outline-focus outline-offset-2 outline-ring outline-solid",
  pressed: "bg-primary-pressed",
  disabled: "",
  loading: "",
} as const;
type State = keyof typeof STATES;

export function Contract() {
  const [active, setActive] = useState<Line>("height");
  const [state, setState] = useState<State>("focus");
  const sheet = useRef<HTMLDivElement>(null);
  const [sizes, setSizes] = useState<Partial<Record<Line, string>>>({});

  // Read from the page and not from a list, so the drawing stays right when the tokens change.
  useEffect(() => {
    const button = sheet.current?.querySelector("[data-slot=button]");
    if (!button) return;
    const read = () => {
      const style = getComputedStyle(button);
      const size = (css: "height" | "paddingInlineStart" | "borderTopLeftRadius" | "fontSize") =>
        `${Math.round(Number.parseFloat(style[css]) * 10) / 10} px`;
      setSizes({
        height: size("height"),
        padding: size("paddingInlineStart"),
        radius: size("borderTopLeftRadius"),
        text: size("fontSize"),
      });
    };
    read();
    const watch = new ResizeObserver(read);
    watch.observe(button);
    return () => watch.disconnect();
  }, []);

  return (
    <section className="overflow-x-clip bg-muted py-section">
      <div className="mx-auto grid max-w-wide gap-x-16 gap-y-stack-lg px-gutter lg:grid-cols-[1.35fr_1fr]">
        <h2 className="max-w-[14ch] text-balance text-display-md">Every component comes with a contract</h2>
        <p className="max-w-reading self-end text-pretty text-body-lg text-muted-foreground">
          It says which parts, options, states and tokens a component has, in words an agent can follow and a machine can check. Change the
          contract and the component has to follow. Change the component alone and the check stops you.
        </p>

        <div ref={sheet} className="flex min-w-0 flex-col gap-stack-lg">
          <div className="drawing" data-active={active} aria-hidden>
            <div className="drawing-frame">
              <div className="drawing-button">
                <Button size="lg" tabIndex={-1} className={STATES[state]} disabled={state === "disabled"} loading={state === "loading"}>
                  Save changes
                </Button>
              </div>
              <Measure id="height">{sizes.height}</Measure>
              <Measure id="padding">{sizes.padding}</Measure>
              <Measure id="radius">{sizes.radius}</Measure>
              <Measure id="text">{sizes.text}</Measure>
              <Measure id="background">{LINES[0].token}</Measure>
              <Measure id="focus-ring">{LINES[5].token}</Measure>
            </div>
          </div>
          <ToggleGroup
            aria-label="State of the button"
            value={[state]}
            onValueChange={(value) => value[0] && setState(value[0] as State)}
            className="self-start"
          >
            {Object.keys(STATES).map((name) => (
              <ToggleGroupItem key={name} value={name}>
                {name[0]!.toUpperCase() + name.slice(1)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </div>

        <figure className="self-start overflow-hidden rounded-card border border-thin border-border bg-card text-card-foreground">
          <figcaption className="border-b-thin border-border px-inset-card py-inset-cell text-label-md">
            design/contracts/button.yaml
          </figcaption>
          <div className="py-inset-cell text-code-md">
            <Yaml>name: button</Yaml>
            <Yaml>states: [rest, hover, focus, pressed, disabled, loading]</Yaml>
            <Yaml>tokens:</Yaml>
            {LINES.map(({ id, written }) => (
              <button
                key={id}
                type="button"
                aria-pressed={active === id}
                style={indented(2)}
                onPointerEnter={() => setActive(id)}
                onFocus={() => setActive(id)}
                onClick={() => setActive(id)}
                className="yaml w-full cursor-pointer text-start outline-none transition-control focus-visible:outline-focus focus-visible:-outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid aria-pressed:bg-selected aria-pressed:text-selected-foreground"
              >
                {"  "}
                {id}: <Value>{written}</Value>
              </button>
            ))}
            <Yaml>accessibility:</Yaml>
            <Yaml indent={2}>
              {"  "}keys: {"{ Enter: activate, Space: activate }"}
            </Yaml>
            <Yaml indent={2}>{"  "}contrast:</Yaml>
            <Yaml indent={4}>
              {"    "}- {"{ part: label, on: root, min: 4.5, states: [rest, hover, pressed] }"}
            </Yaml>
          </div>
        </figure>
      </div>
    </section>
  );
}

const indented = (spaces: number) => ({ "--indent": spaces }) as CSSProperties;

function Yaml({ indent = 0, children }: { indent?: number; children: ReactNode }) {
  return (
    <p className="yaml text-muted-foreground" style={indented(indent)}>
      {children}
    </p>
  );
}

/** Moves to the next line as a whole when it does not fit, and only breaks after a dot when it is wider than a line. */
function Value({ children }: { children: string }) {
  return (
    <span className="inline-block max-w-full indent-0">
      {children.split(/(?<=\.)/).map((part, i) => (
        <Fragment key={i}>
          {i > 0 && <wbr />}
          {part}
        </Fragment>
      ))}
    </span>
  );
}

function Measure({ id, children }: { id: Line; children: ReactNode }) {
  return (
    <span className={cn("measure", `measure-${id}`)} data-line={id}>
      <i />
      <b>{children}</b>
    </span>
  );
}
