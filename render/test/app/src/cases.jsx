// One small component per check: a correct one, and next to it the same with one mistake.
import { useEffect, useId, useRef, useState } from "react";

const slot = { "data-slot": "thing" };
const cx = (...names) => names.filter(Boolean).join(" ");
const Icon = ({ d = "M4 10h12M10 4v12", ...props }) => (
  <svg className="icon" viewBox="0 0 20 20" aria-hidden="true" {...props}>
    <path d={d} />
  </svg>
);

// Buttons

function Button({ loading, disabled, tone, className, children = "Save changes", ...props }) {
  return (
    <button {...slot} type="button" className={cx("button", className)} disabled={disabled} style={tone === "plain" ? { background: "#333" } : undefined} {...props}>
      {children}
    </button>
  );
}
export const good = (props) => <Button {...props} />;
export const toned = (props) => <Button {...props} />;
export const throws = () => {
  throw new Error("Cannot read the order.");
};
export const wrongRole = ({ onClick }) => <div {...slot} tabIndex={0} className="button" onClick={onClick}>Save changes</div>;
export const noName = (props) => <Button {...props}><Icon /></Button>;
export const named = (props) => <Button aria-label="Add" {...props}><Icon /></Button>;
/** Only listens to Enter. */
export const deafToSpace = ({ onClick }) => (
  <div {...slot} role="button" tabIndex={0} className="button" onClick={onClick} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.click()}>
    Save changes
  </div>
);
export const noRing = (props) => <Button className="no-ring" {...props} />;
export const faintRing = (props) => <Button className="faint-ring" {...props} />;
export const thinRing = (props) => <Button className="thin-ring" {...props} />;
export const shadowRing = (props) => <Button className="shadow-ring" {...props} />;
/** The transparent outline gets a colour from the system when it replaces the others. */
export const shadowRingAndOutline = (props) => <Button className="shadow-ring kept" {...props} />;
export const outerRing = (props) => <span className="outer-ring" style={{ display: "inline-block", borderRadius: 8 }}><Button {...props} /></span>;
/** Small and round, so smoothing leaves few whole pixels in the ring. The colour is close to the limit. */
export const roundRing = (props) => <Button className="round" aria-label="Add" {...props}><Icon /></Button>;
export const roundThinRing = (props) => <Button className="round thin-ring" aria-label="Add" {...props}><Icon /></Button>;
/** The edge stands out and is thin. The ring is wide enough and faint. */
export const faintRingAndEdge = (props) => <Button className="edge faint-ring" {...props} />;
/** The ring is there, but the box around it cuts it off. */
export const clippedRing = (props) => <div style={{ overflow: "hidden", width: "fit-content" }}><Button style={{ display: "block" }} {...props} /></div>;
export const oneToneFaint = ({ tone, ...props }) => <Button {...props} style={tone === "plain" ? { background: "#d4d4d4" } : undefined} />;
export const faintHover = (props) => <Button className="faint-hover" {...props} />;
export const faintPress = (props) => <Button className="faint-press" {...props} />;
/** Passes on paper: white on blue. The transparency makes it fail. */
export const seeThrough = (props) => <Button style={{ opacity: 0.55 }} {...props} />;
export const faintIcon = (props) => <Button aria-label="Add" style={{ color: "#5b7fe0" }} {...props}><Icon /></Button>;
/** 3.8:1, which is enough for an icon and too little for text. */
const Label = ({ color = "#a9c0f7", children, ...props }) => <Button aria-label="Add" style={{ color }} {...props}><span data-slot="thing-label">{children}</span></Button>;
export const paleIcon = (props) => <Label {...props}><Icon /></Label>;
export const paleLabel = (props) => <Label {...props}>Add</Label>;
export const paleIconAlone = (props) => <Label color="#5b7fe0" {...props}><Icon /></Label>;
/** The icon is fine, and stands on something that is not its parent. */
export const iconOnPlate = (props) => (
  <Button aria-label="Add" style={{ background: "#fff" }} {...props}>
    <i style={{ position: "absolute", inset: 0, background: "#1d4ed8", borderRadius: 7 }} />
    <Icon style={{ position: "relative" }} />
  </Button>
);
export const stillWorks = ({ disabled, ...props }) => <Button aria-disabled={disabled} {...props} />;
export const notAnnounced = ({ disabled, onClick, ...props }) => <Button {...props} onClick={disabled ? undefined : onClick} style={{ opacity: disabled ? 0.5 : 1 }} />;
export const keyTrap = (props) => <Button {...props} onKeyDown={(e) => e.key === "Tab" && e.preventDefault()} />;

const Loading = ({ loading, onClick, busy = true, children, ...props }) => (
  <Button aria-busy={(busy && loading) || undefined} aria-disabled={loading || undefined} onClick={loading ? undefined : onClick} {...props}>
    {children ?? "Save changes"}
  </Button>
);
export const loads = (props) => <Loading {...props} />;
export const loadsWider = (props) => <Loading {...props}>Save changes{props.loading && " now, please wait"}</Loading>;
export const loadsNameless = (props) => <Loading {...props} style={{ width: 160, height: 38 }}>{props.loading ? <Icon /> : "Save changes"}</Loading>;
export const loadsAway = ({ loading, ...props }) => <Loading loading={loading} {...props} disabled={loading} key={String(loading)} />;
export const loadsQuietly = (props) => <Loading {...props} busy={false} />;
export const loadsAndWorks = ({ loading, ...props }) => <Button aria-busy={loading || undefined} {...props} />;

// Sizes

const Small = ({ size = 18, style, ...props }) => (
  <button type="button" aria-label="Close" {...slot} style={{ width: size, height: size, padding: 0, border: "2px solid #1a1a1a", background: "#fff", ...style }} {...props} />
);
export const roomy = (props) => <Button className="roomy" {...props} />;
export const lowOnTouch = (props) => <Button {...props} />;
export const smallTarget = (props) => <Small {...props} />;
export const crowded = (props) => <div style={{ display: "flex", gap: 2 }}><Small {...props} /><Small aria-label="Open" {...props} /></div>;
export const near = (props) => <div className="near"><Small {...props} /><Small aria-label="Open" {...props} /></div>;
export const linkInText = () => <p>Read the <a {...slot} href="#rules" className="link">refund rules</a> before you buy.</p>;

// Things that are on or off

function Check({ initial = false, disabled, className, onChange, ...props }) {
  const [on, set] = useState(initial);
  return (
    <button type="button" {...slot} role="checkbox" aria-label="Receipt" aria-checked={on} disabled={disabled} className={cx("box", className)} {...props} onClick={(e) => (props.onClick?.(e), set(!on))} />
  );
}
export const check = (props) => <Check className="large" {...props} />;
export const checkFlat = (props) => <Check className="large flat" {...props} />;
export const checkEdgeless = (props) => <Check className="large edgeless" {...props} />;
export const checkFaint = (props) => <Check className="large" style={{ borderColor: "#d4d4d4" }} {...props} />;

function Range({ silent, onClick }) {
  const [value, set] = useState(40);
  const by = { ArrowRight: 10, ArrowLeft: -10, ArrowUp: silent ? 0 : 10, Home: -value, End: 100 - value };
  return (
    <div {...slot} role="slider" tabIndex={0} aria-label="Tickets" aria-valuemin={0} aria-valuemax={100} aria-valuenow={value} onClick={onClick}
      onKeyDown={(e) => by[e.key] && set(Math.min(100, Math.max(0, value + by[e.key])))} style={{ width: 200, height: 30, border: "2px solid #767676" }}>
      <div style={{ width: `${value}%`, height: "100%", background: "#1d4ed8" }} />
    </div>
  );
}
export const slider = (props) => <Range {...props} />;
export const sliderDeaf = (props) => <Range silent {...props} />;

function Tabs({ stuck }) {
  const [on, set] = useState(0);
  const names = ["Orders", "Guests", "Payouts"];
  const move = (e) => {
    const to = { ArrowRight: on + 1, ArrowLeft: on - 1, Home: stuck ? on : 0, End: 2 }[e.key];
    if (to === undefined || !names[to]) return;
    set(to);
    e.currentTarget.children[to].focus();
  };
  return (
    <div {...slot} role="tablist" aria-label="Concert" onKeyDown={move}>
      {names.map((name, i) => (
        <button key={name} type="button" role="tab" aria-selected={i === on} tabIndex={i === on ? 0 : -1} className="button" style={{ marginInlineEnd: 8, borderBottom: i === on ? "4px solid #fff" : undefined }} onClick={() => set(i)}>
          {name}
        </button>
      ))}
    </div>
  );
}
export const tabs = () => <Tabs />;
export const tabsWithoutHome = () => <Tabs stuck />;

// Fields

function Field({ connected = true, invalid, children, ...props }) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>Email</label>
      <input {...slot} id={id} className="input" defaultValue="kari" aria-invalid={invalid} aria-describedby={invalid && connected ? `${id}-error` : undefined} {...props} />
      {invalid && <span id={`${id}-error`}>Add the part after the @.</span>}
    </div>
  );
}
export const field = (props) => <Field invalid {...props} />;
export const fieldUnconnected = (props) => <Field invalid connected={false} {...props} />;
export const fieldNoRing = (props) => <Field className="input no-ring" {...props} />;
export const fieldNoLabel = ({ onClick }) => <input {...slot} className="input" onClick={onClick} />;

// Layers

/** `lose` is one thing that a layer must do and that this one leaves out. */
function Layer({ lose, role = "dialog", wide, tall, area, more }) {
  const [open, set] = useState(false);
  const trigger = useRef(null);
  const popup = useRef(null);
  const title = useId();
  useEffect(() => {
    if (open && lose !== "start") popup.current.querySelector("button").focus();
  }, [open, lose]);
  const close = () => (set(false), lose !== "return" && trigger.current.focus());
  const keys = (e) => {
    if (e.key === "Escape" && lose !== "escape") close();
    if (e.key !== "Tab" || lose === "inside") return;
    const stops = [...popup.current.querySelectorAll("button")];
    const to = stops.indexOf(document.activeElement) + (e.shiftKey ? -1 : 1);
    e.preventDefault();
    stops.at(to % stops.length).focus();
  };
  return (
    <>
      <button ref={trigger} type="button" data-slot="thing-trigger" className="button" onClick={() => set(true)}>Rename event</button>
      {open && (
        <div {...slot} ref={popup} role={role} aria-modal={lose !== "behind" || undefined} aria-labelledby={title} className="popup" onKeyDown={keys} style={{ width: wide, maxWidth: wide, ...tall }}>
          <h2 id={title}>Rename event</h2>
          <div style={area}>
            {tall && <div style={{ height: 380 }} />}
            {more}
            <button type="button" className="button" onClick={close}>Cancel</button> <button type="button" className="button" onClick={close}>Save</button>
          </div>
        </div>
      )}
    </>
  );
}
export const layer = () => <Layer />;
export const layerWithoutStart = () => <Layer lose="start" />;
export const layerWithoutEscape = () => <Layer lose="escape" />;
export const layerWithoutReturn = () => <Layer lose="return" />;
export const layerWithoutInside = () => <Layer lose="inside" />;
export const layerWithoutBehind = () => <Layer lose="behind" />;
export const layerWrongRole = () => <Layer role="region" />;
export const layerTooWide = () => <Layer wide="500px" />;
/** The browser scrolls to the button that gets focus. After that nobody can go back, because there is no scrollbar. */
export const layerCutOff = () => <Layer tall={{ maxHeight: "90vh", overflow: "hidden" }} />;
export const layerThatScrolls = () => <Layer tall={{ maxHeight: "90vh", overflow: "auto" }} />;
export const layerWithScrollArea = () => <Layer tall={{ maxHeight: "90vh", overflow: "hidden", display: "flex", flexDirection: "column" }} area={{ overflow: "auto" }} />;
/** On a small screen people see one at a time, and a button brings in the next one. */
function Slides() {
  const [at, set] = useState(0);
  const slide = (size) => <div key={size} style={{ transform: `translateX(${-100 * at}%)` }}><button type="button" className="button">{size}</button></div>;
  return (
    <>
      <div className="slides">{["Small", "Medium", "Large"].map(slide)}</div>
      <button type="button" className="button" onClick={() => set((at + 1) % 3)}>Next size</button>
    </>
  );
}
export const layerWithSlides = () => <Layer more={<Slides />} />;
/** On a small screen this part has no height until people ask for it. */
export const layerThatFolds = () => <Layer more={<div className="folded"><button type="button" className="button">Advanced</button></div>} />;
/** Large screens have no trigger, so it has to be opened on a small one. */
export const layerOnSmallScreens = () => <div className="only-small"><Layer /></div>;
export const smallLayerWithoutEscape = () => <div className="only-small"><Layer lose="escape" /></div>;
/** The browser's own dialog does all of it. */
export const nativeLayer = () => {
  const dialog = useRef(null);
  return (
    <>
      <button type="button" data-slot="thing-trigger" className="button" onClick={() => dialog.current.showModal()}>Rename event</button>
      <dialog {...slot} ref={dialog} aria-label="Rename event">
        <button type="button" className="button" onClick={() => dialog.current.close()}>Cancel</button> <button type="button" className="button">Save</button>
      </dialog>
    </>
  );
};

// Layout

export const text = () => <p {...slot} style={{ maxWidth: 480 }}>Guests get the full price back until 14 days before the event starts.</p>;
export const tooWide = () => <div {...slot} style={{ width: 560, border: "1px solid" }}>Guests get their money back.</div>;
/** Has room for one line and cuts off the second. */
export const cutOff = () => <div {...slot} style={{ height: 24, overflow: "hidden" }}>Guests get the full price back until 14 days before the event starts.</div>;
/** Just enough room, until the lines grow. */
export const tight = () => <div {...slot} style={{ height: 40, width: 260, lineHeight: 1.2, overflow: "hidden" }}>Guests get the full price back until 14 days before it.</div>;
export const collides = () => (
  <div {...slot} style={{ position: "relative", height: 30 }}>
    <span style={{ position: "relative", float: "left" }}>Rename the summer festival</span>
    <span style={{ position: "relative", float: "right", marginInlineStart: -120 }}>Saved just now by Kari</span>
  </div>
);
export const pushedLeft = () => <div {...slot} style={{ width: 300 }}><p style={{ marginLeft: 40 }}>Refund</p></div>;
export const pushedStart = () => <div {...slot} style={{ width: 200 }}><p style={{ marginInlineStart: 40 }}>Refund <b>all</b> of it.</p></div>;
export const leftText = () => <p {...slot} style={{ width: 300, textAlign: "left" }}>Refund</p>;
const next = { className: "icon lucide-chevron-right", d: "M7 4l6 6-6 6" };
export const arrow = () => <span {...slot}>Next <Icon {...next} /></span>;
export const mirroredArrow = () => <span {...slot}>Next <span className="flip"><Icon {...next} style={{ scale: "var(--flip)" }} /></span></span>;

// Movement

export const spins = () => <div {...slot} className="spin" />;
export const calm = () => <div {...slot} className="spin calm" />;
export const fades = () => <div {...slot} className="fade" />;
