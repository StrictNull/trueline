// Runs in the page before the page's own code. The checks in Node call it through `window.trueline`.
(() => {
  const CONTROLS =
    'a[href],button,input:not([type="hidden"]),select,textarea,summary,[contenteditable="true"],' +
    ["button", "link", "checkbox", "radio", "switch", "tab", "menuitem", "menuitemcheckbox", "menuitemradio", "option", "slider", "combobox", "spinbutton"]
      .map((role) => `[role="${role}"]`)
      .join();
  const POPUPS = '[role="dialog"],[role="alertdialog"],[role="menu"],[role="listbox"],[role="tooltip"],dialog[open],[popover]:popover-open';
  const OFF = ':disabled,[aria-disabled="true"],[data-disabled]';
  const GUARD = "[data-base-ui-focus-guard],[data-radix-focus-guard]";

  const T = (window.trueline = { crashes: [], calls: 0, clicks: 0, refs: [] });
  const all = (selector, root = document) => [...root.querySelectorAll(selector)].filter((el) => !el.closest("[data-trueline]"));
  const near = (a, b, by = 1) => Math.abs(a - b) <= by;

  T.ref = (el) => {
    if (!el) return -1;
    const at = T.refs.indexOf(el);
    return at < 0 ? T.refs.push(el) - 1 : at;
  };
  /** Only there for screen readers: in a box of 1 px that hides the rest. */
  const tucked = (el) => {
    for (let at = el; at && at !== document.body; at = at.parentElement) {
      const { width, height } = at.getBoundingClientRect();
      if (width <= 1 && height <= 1 && getComputedStyle(at).overflow !== "visible") return true;
    }
    return false;
  };
  const shown = (el) => {
    const { width, height } = el.getBoundingClientRect();
    return width > 1 && height > 1 && el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && !tucked(el);
  };
  const center = (el) => el.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
  /** The ways to scroll in a box with `overflow: hidden`. We and the browser can, and people cannot, because it has no scrollbar. */
  const closed = (box) => {
    const s = getComputedStyle(box);
    return [s.overflowX === "hidden" && "scrollLeft", s.overflowY === "hidden" && "scrollTop"].filter(Boolean);
  };
  /** Where such boxes were when the page was ready. */
  let ready = [];
  T.keep = () => {
    const boxes = all("body *").filter((el) => el.scrollWidth > el.clientWidth || el.scrollHeight > el.clientHeight);
    ready = boxes.flatMap((box) => closed(box).map((way) => [box, way, box[way]]));
  };
  T.putBack = () => ready.forEach(([box, way, was]) => box[way] !== was && (box[way] = was));
  const box = (el) => {
    const { x, y, width, height } = el.getBoundingClientRect();
    return { x, y, width, height };
  };

  addEventListener("click", () => T.clicks++, true);
  // A link would take us away from the page that is being tested.
  addEventListener("click", (e) => window.trueline.mount && e.target.closest?.("a[href]") && e.preventDefault());
  addEventListener("submit", (e) => window.trueline.mount && e.preventDefault());

  const PARTS = { navigation: "nav", banner: "header", contentinfo: "footer", complementary: "aside", alertdialog: "dialog" };
  /** The part of a page around an element, because a page can have ten links with the same name. */
  const part = (el) => {
    const around = el.parentElement?.closest('dialog,header,nav,aside,footer,form,[role="dialog"],[role="alertdialog"],[role="navigation"],[role="banner"],[role="complementary"],[role="contentinfo"],:is(section,main)[aria-label]');
    if (!around) return;
    const role = around.getAttribute("role");
    const name = around.getAttribute("aria-label") ?? document.getElementById(around.getAttribute("aria-labelledby"))?.innerText;
    return [`<${PARTS[role] ?? role ?? around.localName}>`, name && JSON.stringify(name.trim().slice(0, 40))].filter(Boolean).join(" ");
  };

  /** What a person would call an element, and where it is in the source. */
  T.describe = (ref) => {
    const el = typeof ref === "number" ? T.refs[ref] : ref;
    const owner = el.closest("[data-slot]");
    const text = (el.getAttribute("aria-label") ?? (el.innerText || el.labels?.[0]?.innerText || "")).trim().replaceAll(/\s+/g, " ").slice(0, 40);
    const look = el.getAttribute("class") ?? "";
    const allow = [];
    for (let e = el.closest("[data-trueline-allow]"); e; e = e.parentElement?.closest("[data-trueline-allow]")) allow.push(e.dataset.truelineAllow);
    return {
      slot: owner?.dataset.slot,
      inside: owner !== el,
      tag: el.localName,
      text: text || el.getAttribute("placeholder") || el.id || look.slice(0, 40),
      part: owner || el.closest("[data-cell]") ? undefined : part(el),
      // The same for every row of a list.
      like: `${el.localName} ${look}`,
      cell: Number(el.closest("[data-cell]")?.dataset.cell ?? 0),
      ...(allow.length && { allow }),
    };
  };

  /** The same for controls that are written in the same way in the same kind of place, such as the links of a menu. */
  T.kind = (ref) => {
    const around = [];
    for (let at = T.refs[ref]; at && at !== document.body; at = at.parentElement) around.push(`${at.localName}.${at.getAttribute("class") ?? ""}`);
    return around.join(" ");
  };

  // Colour

  const probe = document.createElement("i");
  const colors = new Map();
  /** Red, green, blue and alpha from 0 to 1, for any CSS colour. */
  function parse(css, scope) {
    const key = scope ? `${css} ${getComputedStyle(scope).colorScheme}` : css;
    if (!colors.has(key)) {
      (scope ?? document.documentElement).append(probe);
      probe.style.color = "";
      probe.style.color = `color(from ${css} srgb r g b / alpha)`;
      const got = getComputedStyle(probe).color.match(/-?[\d.]+(e-\d+)?|none/g)?.map((n) => (n === "none" ? 0 : Number(n)));
      probe.remove();
      colors.set(key, got && [...got.slice(0, 3).map((n) => Math.min(1, Math.max(0, n))), got[3] ?? 1]);
    }
    return colors.get(key);
  }
  const under = (top, [r, g, b, a]) => {
    const rest = a * (1 - top[3]);
    return [top[0] + r * rest, top[1] + g * rest, top[2] + b * rest, top[3] + rest];
  };
  /**
   * The colour that reaches the eye when `ink` is painted on `el`: every fill behind it, with transparency.
   * `null` when a picture, a gradient or a filter makes that impossible to say.
   */
  function paint(ink, el) {
    const start = ink && parse(ink);
    let sum = start ? [start[0] * start[3], start[1] * start[3], start[2] * start[3], start[3]] : [0, 0, 0, 0];
    for (let at = el; at; at = at.parentElement) {
      const s = getComputedStyle(at);
      if (s.filter !== "none" || s.mixBlendMode !== "normal" || (sum[3] < 0.999 && s.backgroundImage !== "none")) return null;
      sum = under(sum, parse(s.backgroundColor)).map((n) => n * Number(s.opacity));
    }
    return under(sum, parse("Canvas", document.documentElement)).slice(0, 3);
  }
  const light = (c) => {
    const [r, g, b] = c.map((n) => (n <= 0.04045 ? n / 12.92 : ((n + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (a, b) => {
    const [x, y] = [light(a), light(b)].sort((m, n) => n - m);
    return (x + 0.05) / (y + 0.05);
  };
  const hex = (c) => `#${c.map((n) => Math.round(n * 255).toString(16).padStart(2, "0")).join("")}`;
  const measured = (el, ink, on, more) => ({
    el: T.ref(el), ratio: ratio(ink, on), ink: hex(ink), on: hex(on), rgb: on.map((n) => Math.round(n * 255)), ...more,
  });

  /** The strongest contrast in a drawing: a logo may have pale parts. */
  function drawing(svg) {
    const inks = all("path,line,circle,rect,polyline,polygon,ellipse,use", svg).flatMap((shape) => {
      const s = getComputedStyle(shape);
      return [s.stroke, s.fill].filter((c) => c !== "none" && !c.startsWith("url") && parse(c)?.[3]);
    });
    const on = paint(null, svg);
    const seen = [...new Set(inks)].map((ink) => paint(ink, svg)).filter(Boolean);
    if (!on || !seen.length) return null;
    const ink = seen.reduce((a, b) => (ratio(b, on) > ratio(a, on) ? b : a));
    return measured(svg, ink, on);
  }
  const words = (el) => {
    const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) if (walk.currentNode.data.trim() && shown(walk.currentNode.parentElement)) return true;
    return false;
  };
  /** Icons that carry the meaning alone. One beside words repeats them, so it is left out. */
  T.icons = () =>
    all("svg")
      .filter((svg) => shown(svg) && !svg.closest(OFF))
      .filter((svg) => {
        const control = svg.closest(CONTROLS);
        return control ? !words(control) : svg.getAttribute("role") === "img";
      })
      .map(drawing)
      .filter(Boolean);

  const ON = {
    checked: '[aria-checked="true"],[data-checked],:checked',
    mixed: '[aria-checked="mixed"],[data-indeterminate]',
    selected: '[aria-selected="true"],[aria-pressed="true"],[aria-current]:not([aria-current="false"]),[data-selected],[data-pressed],[data-active]',
    invalid: '[aria-invalid="true"],[data-invalid]',
    "read-only": "[readonly],[data-readonly]",
  };
  /** The pairs a contract lists, except text, which axe measures. */
  T.marks = (pairs) =>
    pairs.flatMap(({ slot, property, min, inside, states }) =>
      all(`[data-slot="${slot}"]`)
        .filter((el) => shown(el) && !el.closest(OFF))
        .filter((el) => {
          const now = Object.keys(ON).filter((s) => el.closest(ON[s]));
          return now.length ? now.every((s) => states.includes(s)) : states.includes("rest");
        })
        .flatMap((el) => {
          if (property === "color") {
            const svgs = el.localName === "svg" ? [el] : words(el) ? [] : all("svg", el).filter(shown);
            // What the contract asks for a part with text is about its letters. An icon that stands there alone needs 3.
            const least = el.localName === "svg" ? min : Math.min(min, 3);
            return svgs.map(drawing).filter(Boolean).map((m) => ({ ...m, min: least }));
          }
          // The part may be the rail, and the fill the piece that moves in it.
          if (property === "background") el = [el, ...el.querySelectorAll("*")].find((e) => parse(getComputedStyle(e).backgroundColor)?.[3]);
          if (!el) return [];
          const s = getComputedStyle(el);
          const side = ["Top", "Right", "Bottom", "Left"].find((d) => Number.parseFloat(s[`border${d}Width`]) && s[`border${d}Style`] !== "none");
          const fill = paint(null, el);
          const on = inside ? fill : paint(null, el.parentElement);
          if (!on || !fill || (property === "border" && !side)) return [];
          // A see-through edge lets the fill of its own element show, unless that ends before the edge.
          const line = side && paint(s[`border${side}Color`], s.backgroundClip === "border-box" ? el : el.parentElement);
          // An edge that is faint does no harm when the fill already stands out.
          const ink = property === "border" && line && ratio(line, on) >= ratio(fill, on) ? line : fill;
          return [measured(el, ink, on, { min })];
        }),
    );

  /**
   * For text axe is not sure about, such as text on a picture. Gives its colour and place, and hides it until `T.unhide`, so a
   * screenshot shows only what is behind it.
   */
  T.hideText = (ref) => {
    const el = T.refs[ref];
    const s = getComputedStyle(el);
    const ink = parse(s.color);
    const line = lines(el).find((l) => l.el === el)?.rects[0];
    if (!line || !ink[3]) return null;
    center(el);
    const range = document.createRange();
    range.selectNodeContents([...el.childNodes].find((n) => n.nodeType === 3 && n.data.trim()));
    const r = range.getClientRects()[0];
    const [x, y] = [Math.max(0, r.left), Math.max(0, r.top)];
    const [width, height] = [Math.min(innerWidth, r.right) - x, Math.min(innerHeight, r.bottom) - y];
    const top = document.elementFromPoint(x + width / 2, y + height / 2);
    // Something in front of it, so this is not what people read now.
    if (width < 2 || height < 2 || !(top && (el.contains(top) || top.contains(el)))) return null;
    let opacity = ink[3];
    for (let at = el; at; at = at.parentElement) opacity *= Number(getComputedStyle(at).opacity);
    T.hidden = [el, el.getAttribute("style")];
    el.style.cssText += ";color:transparent!important;-webkit-text-fill-color:transparent!important;text-shadow:none!important";
    const size = Number.parseFloat(s.fontSize);
    return {
      ink: ink.slice(0, 3).map((n) => n * 255), opacity,
      min: size >= 24 || (size >= 18.66 && Number(s.fontWeight) >= 700) ? 3 : 4.5,
      frame: { x: x + scrollX, y: y + scrollY, width, height },
    };
  };
  T.unhide = () => {
    const [el, style] = T.hidden;
    if (style === null) el.removeAttribute("style");
    else el.setAttribute("style", style);
  };
  /** Chromium gives text the forced colour, but says it is still the old one in the property that axe reads first. */
  const asForced = () => {
    if (!matchMedia("(forced-colors: active)").matches) return [];
    return all("body *").flatMap((el) => {
      const s = getComputedStyle(el);
      if (s.webkitTextFillColor === s.color) return [];
      const before = el.getAttribute("style");
      el.style.setProperty("-webkit-text-fill-color", s.color, "important");
      return [[el, before]];
    });
  };

  /** Behind an open dialog the page often cannot scroll, and axe says nothing about what is below the screen then. */
  const asScrolling = () => {
    const locked = [document.documentElement, document.body].filter((el) => /hidden|clip/.test(getComputedStyle(el).overflowY));
    return locked.map((el) => {
      const before = el.getAttribute("style");
      el.style.setProperty("overflow", "visible", "important");
      return [el, before];
    });
  };

  T.axe = async ({ rules, opened }) => {
    const changed = [...asForced(), ...asScrolling()];
    const exclude = ["[data-trueline]", ...GUARD.split(","), ...(opened ? ["[data-cell]"] : [])].filter((s) => document.querySelector(s));
    const result = await axe.run(exclude.length ? { exclude: exclude.map((s) => [s]) } : document, {
      runOnly: rules ?? { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22a", "wcag22aa"] },
      // Does not see an enlarged hit area. `targets` does.
      rules: rules ? {} : { "target-size": { enabled: false } },
      resultTypes: ["violations", "incomplete"],
      // What is in a frame has an address of its own.
      iframes: false,
      elementRef: true,
    });
    for (const [el, before] of changed) before === null ? el.removeAttribute("style") : el.setAttribute("style", before);
    const repeated = new Set(all("[id]").map((el) => el.id).filter((id, i, ids) => ids.indexOf(id) !== i));
    // An example with fixed ids is on the page once per combination here, and once in the product.
    const ours = ({ id }, { element }) => {
      const cell = element.closest("[data-cell]");
      if (id === "color-contrast" || !cell || cell.dataset.cell === "0" || !repeated.size) return true;
      return !all("[id]", cell).some((el) => repeated.has(el.id));
    };
    return {
      passes: result.passes.reduce((n, p) => n + p.nodes.length, 0),
      unsure: result.incomplete.filter((v) => v.id === "color-contrast").flatMap((v) => v.nodes.map((n) => T.ref(n.element))),
      violations: result.violations.flatMap((v) =>
        // Text without any colour is there for something else that draws it.
        v.nodes.filter((n) => ours(v, n) && !(v.id === "color-contrast" && !parse(getComputedStyle(n.element).color)?.[3])).map((n) => ({
          id: v.id,
          help: v.help,
          tags: v.tags,
          el: T.ref(n.element),
          data: n.any[0]?.data,
          why: [...n.all, ...n.none, ...n.any][0]?.message,
        })),
      ),
    };
  };

  // Size and position

  const labels = (el) => [...(el.labels ?? el.querySelector("input")?.labels ?? el.parentElement?.querySelector(":scope > input")?.labels ?? [])];
  /** How far a press may land from the middle and still count, including an enlarged hit area. */
  function reach(el, min) {
    const r = el.getBoundingClientRect();
    const [x, y] = [r.x + r.width / 2, r.y + r.height / 2];
    const own = labels(el);
    const hit = (px, py) => {
      const at = document.elementFromPoint(px, py);
      return !!at && (el.contains(at) || own.some((l) => l.contains(at)));
    };
    if (!hit(x, y)) return null;
    const go = (dx, dy) => {
      let n = 0;
      while (n < min && hit(x + dx * (n + 1), y + dy * (n + 1))) n++;
      return n;
    };
    return { width: Math.max(r.width, go(-1, 0) + go(1, 0) + 1), height: Math.max(r.height, go(0, -1) + go(0, 1) + 1) };
  }
  /** Some fields have no line of their own. The box around them has it, and a press on that box counts. */
  const drawn = (el) => {
    if (!el.matches("input,textarea") || Number.parseFloat(getComputedStyle(el).borderTopWidth)) return el;
    const around = [el.parentElement, el.parentElement?.parentElement].find((box) => box && Number.parseFloat(getComputedStyle(box).borderTopWidth));
    return around ?? el;
  };
  T.targets = (min) => {
    const list = all(CONTROLS).filter((el) => shown(el) && !el.closest(OFF) && !el.closest('[aria-hidden="true"],[inert]') && getComputedStyle(el).pointerEvents !== "none");
    const small = [];
    for (const el of list) {
      const r = drawn(el).getBoundingClientRect();
      if (r.width >= min && r.height >= min) continue;
      const s = getComputedStyle(el);
      // Exceptions in 2.5.8: a link in a sentence, and controls the browser draws itself.
      const sentence = s.display === "inline" && [...el.parentElement.childNodes].some((n) => n !== el && n.textContent.trim());
      if (sentence || (el.matches('input[type="checkbox"],input[type="radio"]') && s.appearance !== "none" && near(r.width, 13))) continue;
      center(el);
      const size = reach(el, min);
      if (size && (size.width < min || size.height < min)) small.push({ el, ...size });
    }
    const middle = (el) => {
      const r = el.getBoundingClientRect();
      return [r.x + r.width / 2, r.y + r.height / 2];
    };
    return {
      tested: list.length,
      small: small.map(({ el, width, height }) => {
        const [x, y] = middle(el);
        const crowded = list.some((other) => {
          if (other === el || other.contains(el) || el.contains(other)) return false;
          const r = other.getBoundingClientRect();
          if (Math.hypot(x - Math.min(Math.max(x, r.left), r.right), y - Math.min(Math.max(y, r.top), r.bottom)) < 12) return true;
          const [ox, oy] = middle(other);
          return small.some((s) => s.el === other) && Math.hypot(x - ox, y - oy) < 24;
        });
        // Only the edge of the box around it is missing, such as the border of a field.
        const outer = el.parentElement.getBoundingClientRect().height;
        return { el: T.ref(el), width: Math.floor(width), height: Math.floor(height), crowded, fills: outer >= min && outer - height <= 6 };
      }),
    };
  };

  // Good design

  const CODE = "pre,code,kbd,samp,var";
  const OVER = '[role="dialog"],[role="alertdialog"],dialog';
  /** The name of a font as people know it. Next.js gives its own a name such as `__Geist_5cfdac`, and a width is no other font. */
  const fontOf = (style) => {
    const first = style.fontFamily.split(",")[0].trim().replaceAll(/["']/g, "");
    return first.replace(/^__(.+)_[0-9a-f]{6}$/, "$1").replaceAll("_", " ").replace(/ Variable$/, "").replace(/( (Semi|Extra|Ultra))? ?\b(Condensed|Expanded|Narrow)$/, "");
  };
  /** The colour of the main button, as shadcn and Trueline call it. */
  const main = () => {
    const root = getComputedStyle(document.documentElement);
    for (const name of ["--color-primary", "--primary"]) {
      const value = root.getPropertyValue(name).trim();
      // With Tailwind 3 it holds three numbers.
      if (value) return parse(/^[\d.]+(deg)? [\d.]+% [\d.]+%$/.test(value) ? `hsl(${value})` : value);
    }
  };
  /** What designers agree on and a program can measure. Each part has the elements that are about it. */
  T.design = () => {
    const [fonts, thin, blocks] = [new Map(), [], new Map()];
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    let read = 0;
    while (walk.nextNode()) {
      const [text, el] = [walk.currentNode.data.trim(), walk.currentNode.parentElement];
      // Icons can be letters of a font, in a part of Unicode that has no letters.
      if (!/[\p{L}\p{N}]/u.test(text) || el.closest(`[data-trueline],[aria-hidden="true"],script,style,noscript,svg,textarea,${CODE}`) || !shown(el)) continue;
      const s = getComputedStyle(el);
      const font = fontOf(s);
      if (/mono|code|courier|consolas|menlo|icon|symbol/i.test(font)) continue;
      read++;
      const known = fonts.get(font);
      // A page can show other designs on purpose. Those count apart.
      const excused = !!el.closest('[data-trueline-allow*="font-count"]');
      if (!known || (known.excused && !excused)) fonts.set(font, { font, el: T.ref(el), letters: text.length + (known?.letters ?? 0), excused });
      else known.letters += text.length;
      const [weight, size] = [Number(s.fontWeight), Number.parseFloat(s.fontSize)];
      if (weight < 300 || (weight < 400 && size < 24)) thin.push({ el: T.ref(el), weight, size: Math.round(size) });
      let block = el;
      while (/^(inline|contents)/.test(getComputedStyle(block).display) && block !== document.body) block = block.parentElement;
      blocks.set(block, true);
    }
    const long = [];
    for (const block of blocks.keys()) {
      const text = block.innerText.trim().replaceAll(/\s+/g, " ");
      if (text.length < 120 || [...blocks.keys()].some((other) => other !== block && block.contains(other))) continue;
      const range = document.createRange();
      range.selectNodeContents(block);
      const rows = new Map();
      for (const r of range.getClientRects()) {
        if (r.width < 2) continue;
        const middle = r.y + r.height / 2;
        const row = [...rows.keys()].find((y) => near(y, middle, r.height / 2)) ?? middle;
        const [left, right] = rows.get(row) ?? [r.left, r.right];
        rows.set(row, [Math.min(left, r.left), Math.max(right, r.right)]);
      }
      const widths = [...rows.values()].map(([left, right]) => right - left);
      if (widths.length < 3) continue;
      // The last line is mostly shorter, so it counts for as much as it is filled.
      const letters = Math.round((text.length * Math.max(...widths)) / widths.reduce((a, b) => a + b, 0));
      const most = /[\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]/.test(text) ? 40 : 80;
      long.push({ el: T.ref(block), letters, most, length: text.length, size: Math.round(Number.parseFloat(getComputedStyle(block).fontSize) * 10) / 10 });
    }

    const color = main();
    const buttons = !color ? [] : all('a[href],button,[role="button"],input[type="submit"]')
      .filter((el) => shown(el) && !el.closest(`${OFF},[aria-hidden="true"],[inert],header,nav,aside,footer,[role="banner"],[role="navigation"]`))
      // A tab or a day that is chosen can have the same colour.
      .filter((el) => !el.matches(`${ON.selected},${ON.checked}`))
      .filter((el) => {
        const fill = parse(getComputedStyle(el).backgroundColor);
        return fill?.[3] > 0.9 && fill.slice(0, 3).every((v, i) => near(v, color[i], 0.012));
      })
      .map((el) => ({ el, name: (el.getAttribute("aria-label") ?? el.innerText ?? el.value ?? "").trim(), over: el.closest(OVER), y: el.getBoundingClientRect().y + scrollY }))
      .sort((a, b) => a.y - b.y);
    const together = [];
    for (const over of new Set(buttons.map((b) => b.over))) {
      const here = buttons.filter((b) => b.over === over);
      // The same button at every row or price is one action.
      for (const [i, a] of here.entries()) {
        const other = here.slice(i + 1).find((b) => b.y - a.y < innerHeight && b.name !== a.name);
        if (!other) continue;
        together.push({ el: T.ref(other.el), first: a.name.slice(0, 40), second: other.name.slice(0, 40) });
        break;
      }
    }

    // One that only screen readers get is a heading too.
    const headings = all('h1,h2,h3,h4,h5,h6,[role="heading"]')
      .filter((el) => el.checkVisibility({ checkVisibilityCSS: true }) && !el.closest(`[aria-hidden="true"],[inert],${OVER}`) && !["presentation", "none"].includes(el.getAttribute("role")))
      .map((el) => ({ el: T.ref(el), level: Number(el.getAttribute("aria-level") ?? el.localName[1]) || 2 }));
    return { read, fonts: [...fonts.values()].sort((a, b) => b.letters - a.letters), thin, long, color: !!color, together, headings, over: !!all(OVER).some(shown) };
  };

  const layerOf = (el) => {
    for (let at = el; at; at = at.parentElement) if (["fixed", "absolute", "sticky"].includes(getComputedStyle(at).position)) return at;
    return document.body;
  };
  const scrolls = (el, axis) => /auto|scroll/.test(getComputedStyle(el)[`overflow${axis}`]);
  /** Lines of text with the element they are in. */
  function lines(root) {
    const out = [];
    const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) {
      const node = walk.currentNode;
      const el = node.parentElement;
      if (!node.data.trim() || el.closest("[data-trueline],script,style,title,noscript") || !shown(el)) continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      const rects = [...range.getClientRects()].filter((r) => r.width > 1 && r.height > 1);
      if (rects.length) out.push({ el, rects });
    }
    return out;
  }
  /** Everything that does not fit: past the side of the screen, cut off, sticking out of its control, or on top of other text. */
  T.layout = (opened) => {
    const wide = document.documentElement.clientWidth;
    const out = [];
    const add = (kind, el, by, more) => out.push({ kind, el: T.ref(el), by: Math.round(by), ...more });
    const roots = opened ? T.popups().map((ref) => T.refs[ref]) : [document.body];
    // What is hidden from screen readers is decoration, or is said somewhere else.
    const texts = roots.flatMap(lines).filter((t) => !t.el.closest('[aria-hidden="true"]'));

    // The browser takes the direction of the screen from the body, and what the body hides when the root says nothing about that.
    const [page, body] = [document.documentElement, document.body].map((el) => getComputedStyle(el));
    const fixed = page.overflowX === "visible" && /hidden|clip/.test(body.overflowX);
    if (document.scrollingElement.scrollWidth > wide + 1 && !/hidden|clip/.test(page.overflowX)) {
      // Nobody can scroll to what is past the other side, such as a link that waits there for the keyboard.
      const over = (el) => {
        const r = el.getBoundingClientRect();
        return body.direction === "rtl" ? -(r.left + scrollX) : r.right + scrollX - wide;
      };
      const past = all("body *").filter((el) => {
        if (!shown(el) || over(el) <= 1) return false;
        for (let at = el.parentElement; at; at = at.parentElement) if (getComputedStyle(at).overflowX !== "visible" && at !== document.body) return false;
        return true;
      });
      const deepest = past.filter((el) => !past.some((other) => other !== el && el.contains(other)));
      // A closed drawer waits past the side as a whole, and a glow has nothing to read. A table that starts on the screen is cut off.
      const isMeant = (el) => {
        let box = el;
        while (box.parentElement !== document.body && over(box.parentElement) > 1) box = box.parentElement;
        const r = box.getBoundingClientRect();
        return !el.innerText?.trim() || (body.direction === "rtl" ? r.right + scrollX <= 1 : r.left + scrollX >= wide - 1);
      };
      for (const el of deepest.slice(0, 3)) add("sideways", el, over(el), { fixed: fixed && isMeant(el) });
    }

    for (const { el, rects } of texts) {
      let cut = false;
      // What is positioned is only cut off by a box that is positioned too.
      for (let at = el, floating = false; at && at !== document.body; at = at.parentElement) {
        const s = getComputedStyle(at);
        const { position } = s;
        if (floating && position === "static") continue;
        if (position !== "static") floating = position === "absolute";
        const hides = (axis) => /hidden|clip/.test(s[`overflow${axis}`]);
        if (!hides("X") && !hides("Y")) {
          if (position === "fixed" || scrolls(at, "X") || scrolls(at, "Y")) break;
          continue;
        }
        const c = at.getBoundingClientRect();
        if (c.width <= 1 || c.height <= 1) break;
        const inside = rects.some((r) => r.right > c.left && r.left < c.right && r.bottom > c.top && r.top < c.bottom);
        if (!inside) break;
        const x = hides("X") ? Math.max(...rects.map((r) => Math.max(c.left - r.left, r.right - c.right))) : 0;
        // The box of a line is higher than its letters.
        const y = hides("Y") ? Math.max(...rects.map((r) => Math.max(c.top - r.top, r.bottom - c.bottom) - r.height * 0.25)) : 0;
        if (x > 2 || y > 2) {
          const shortened = s.textOverflow === "ellipsis" || s.webkitLineClamp !== "none";
          add(shortened ? "shortened" : "cut", el, Math.max(x, y));
          cut = true;
          break;
        }
        if (position === "fixed") break;
      }
      const control = el.closest('button,a[href],[role="button"],[role="tab"],[role="option"],[role="menuitem"]');
      if (!cut && control && getComputedStyle(control).display !== "inline") {
        const c = control.getBoundingClientRect();
        const by = Math.max(...rects.map((r) => Math.max(c.left - r.left, r.right - c.right, (c.top - r.top - r.height * 0.25), (r.bottom - c.bottom - r.height * 0.25))));
        if (by > 2) add("sticks-out", el, by);
      }
    }

    // Only what is seen of a line can be on top of something.
    const seenOf = (el, r) => {
      let { left, right, top, bottom } = r;
      for (let at = el; at && at !== document.body; at = at.parentElement) {
        const s = getComputedStyle(at);
        const c = at.getBoundingClientRect();
        if (s.overflowX !== "visible") (left = Math.max(left, c.left)), (right = Math.min(right, c.right));
        if (s.overflowY !== "visible") (top = Math.max(top, c.top)), (bottom = Math.min(bottom, c.bottom));
      }
      return { left, right, top, bottom, width: right - left, height: bottom - top };
    };
    const parts = texts.map((t) => ({ ...t, rects: t.rects.map((r) => seenOf(t.el, r)).filter((r) => r.width > 0 && r.height > 0), layer: layerOf(t.el) }));
    const meets = (a, b) => {
      const w = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const h = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      return w > 2 && h > 0.35 * Math.min(a.height, b.height) ? Math.min(w, h) : 0;
    };
    const seen = new Set();
    for (const [i, a] of parts.entries()) {
      for (const b of parts.slice(i + 1)) {
        if (a.layer !== b.layer || a.el === b.el || seen.has(b.el)) continue;
        const by = Math.max(0, ...a.rects.flatMap((r) => b.rects.map((q) => meets(r, q))));
        if (by) seen.add(b.el), add("overlaps", b.el, by);
      }
    }
    for (const control of roots.flatMap((root) => all("button,a[href]", root)).filter(shown)) {
      // A link in a text can go on over two lines.
      const boxes = [...control.getClientRects()].map((r) => seenOf(control, r)).filter((c) => c.width > 0 && c.height > 0);
      const layer = layerOf(control);
      for (const { el, rects, layer: on } of parts) {
        if (control.contains(el) || !(layer === control ? layerOf(control.parentElement) === on : layer === on) || seen.has(el)) continue;
        for (const c of boxes) {
          const under = rects.find((r) => meets(r, c) && !(c.left <= r.left && c.right >= r.right && c.top <= r.top && c.bottom >= r.bottom));
          if (under && !seen.has(el)) seen.add(el), add("overlaps", el, meets(under, c));
        }
      }
    }
    return out;
  };
  /** Controls in an open layer that people cannot bring into view. */
  T.unreachable = () =>
    T.popups().flatMap((ref) =>
      all(CONTROLS, T.refs[ref])
        .filter(shown)
        .filter((el) => {
          center(el);
          // Only what is hidden below counts. At the side it may be the next step or picture, which a button brings in, and a
          // box without height is folded.
          const around = [];
          // As above: what is positioned is only held by a box that is positioned too.
          for (let at = el, floating = false; T.refs[ref].contains(at); at = at.parentElement) {
            const { position } = getComputedStyle(at);
            if (floating && position === "static") continue;
            if (at !== el && at.clientHeight > 1 && closed(at).includes("scrollTop")) around.push(at);
            if (position === "fixed") break;
            if (position !== "static") floating = position === "absolute";
          }
          for (const box of around) box.scrollTop = 0;
          const r = el.getBoundingClientRect();
          const isPast = (box) => {
            const [c, y] = [box.getBoundingClientRect(), r.y + r.height / 2];
            return y < c.top || y > c.bottom;
          };
          return r.left < -1 || r.top < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1 || around.some(isPast);
        })
        .map(T.ref),
    );
  /** Distance to the start side of its parent, for elements and lines of text. */
  T.starts = () => {
    const rtl = document.documentElement.dir === "rtl";
    const from = (r, p) => (rtl ? p.right - r.right : r.left - p.left);
    const out = [];
    for (const el of all("[data-cell] *, body > :not(#root) *")) {
      if (!shown(el) || el.closest("svg") !== null && el.localName !== "svg") continue;
      const written = (node) => [...node.childNodes].some((n) => n.nodeType === 3 && n.data.trim());
      const { display, transform, scale } = getComputedStyle(el);
      // Words keep their own order inside a line, so only the line as a whole is compared.
      const loose = display.startsWith("inline") && written(el.parentElement);
      const p = el.parentElement.getBoundingClientRect();
      let line = null;
      if (written(el)) {
        const range = document.createRange();
        range.selectNodeContents(el);
        const [top, ...more] = range.getClientRects();
        // Text in two directions gives more than one box per line.
        const row = [top, ...more].filter((r) => r && near(r.top, top.top, 4));
        if (top) line = from({ left: Math.min(...row.map((r) => r.left)), right: Math.max(...row.map((r) => r.right)) }, el.getBoundingClientRect());
      }
      const arrow = el.localName === "svg" && /(?:chevron|arrow|caret)[\w-]*(?:left|right)/i.exec(el.getAttribute("class") ?? "")?.[0];
      const { a, d } = new DOMMatrix(transform === "none" ? "" : transform);
      out.push({ el: T.ref(el), tag: el.localName, own: loose ? 0 : from(el.getBoundingClientRect(), p), line, arrow, flipped: a * d < 0 || /^-/.test(scale) });
    }
    return out;
  };

  // Focus and state

  const TABBABLE = 'a[href],area[href],button,input,select,textarea,summary,iframe,[contenteditable="true"],[tabindex]';
  const tabbable = (el) => el.tabIndex >= 0 && !el.matches(":disabled") && !el.matches(GUARD) && el.checkVisibility({ checkVisibilityCSS: true }) && !el.closest("[inert]");
  T.stops = (within) => all(TABBABLE, within === undefined ? document : T.refs[within]).filter(tabbable).map(T.ref);
  /** The control a person starts with: the component, its trigger, or the first one in it. */
  T.beginning = (name, stops, root) => {
    const slot = (s) => all(`[data-slot="${s}"]`).map(T.ref).find((ref) => stops.includes(ref));
    const within = stops.find((ref) => T.refs[root]?.contains(T.refs[ref]));
    return slot(name) ?? slot(`${name}-trigger`) ?? within ?? stops[0];
  };
  T.active = () => {
    const el = document.activeElement;
    return el === document.body || !el ? -1 : T.ref(el);
  };
  T.marker = () => document.activeElement?.dataset?.trueline ?? null;
  T.focusMarker = (name) => document.querySelector(`[data-trueline="${name}"]`).focus();
  /** Whether what changes in it is read out by itself. */
  T.live = (name) => {
    const el = all(`[data-slot="${name}"]`).find((e) => e.closest('[aria-live="polite"],[aria-live="assertive"],[role="status"],[role="alert"]'));
    return el ? [{ ref: T.ref(el), name: el.innerText.trim() }] : [];
  };
  T.focus = (ref) => {
    const el = T.refs[ref];
    el.focus();
    // Selected text would look like a mark around the field.
    if (el.setSelectionRange && /^(text|search|tel|url|password)$/.test(el.type)) el.setSelectionRange(el.value.length, el.value.length);
    return document.activeElement === el;
  };
  T.blur = () => document.activeElement?.blur();
  /** Room around the element for a ring, in page coordinates for the screenshot. */
  T.frame = (ref, room, scroll = true) => {
    let el = T.refs[ref];
    if (!el.isConnected) return null;
    // A hidden input has a drawing beside it that shows focus.
    while (!shown(el) && el !== document.body) el = labels(el)[0] ?? el.parentElement;
    if (scroll) center(el);
    const r = el.getBoundingClientRect();
    const [left, top] = [Math.max(0, Math.floor(r.left) - room), Math.max(0, Math.floor(r.top) - room)];
    const [right, bottom] = [Math.min(innerWidth, Math.ceil(r.right) + room), Math.min(innerHeight, Math.ceil(r.bottom) + room)];
    if (right <= left || bottom <= top) return null;
    return { x: left + scrollX, y: top + scrollY, width: right - left, height: bottom - top, box: { x: r.left - left, y: r.top - top, width: r.width, height: r.height } };
  };
  /** The same for a box around it, unless that box is the whole example. */
  T.around = (ref, up, scroll) => {
    let el = T.refs[ref];
    for (let i = 0; i < up; i++) el = el?.parentElement;
    if (!el || (up && (el.matches("[data-cell],body,html") || el.getBoundingClientRect().height > 240))) return null;
    return T.frame(T.ref(el), 8, scroll);
  };
  /**
   * The stops that a bar lies on when they get focus, on the way through the page or on the way back, and which bar.
   * The browser decides where a stop ends up. It thinks that what is under a bar that stays in place can be seen.
   */
  T.covered = (refs) => {
    const bars = all("body *").filter((el) => /fixed|sticky/.test(getComputedStyle(el).position) && shown(el));
    const isSolid = (el) => {
      const s = getComputedStyle(el);
      return parse(s.backgroundColor)[3] * Number(s.opacity) > 0.95;
    };
    const barOn = (el) => {
      while (!shown(el) && el !== document.body) el = labels(el)[0] ?? el.parentElement;
      const r = el.getBoundingClientRect();
      const [left, top, right, bottom] = [Math.max(0, r.left), Math.max(0, r.top), Math.min(innerWidth, r.right), Math.min(innerHeight, r.bottom)];
      if (right - left < 3 || bottom - top < 3) return null;
      let bar = null;
      for (const x of [left + 1, (left + right) / 2, right - 1]) {
        for (const y of [top + 1, (top + bottom) / 2, bottom - 1]) {
          const here = document.elementsFromPoint(x, y);
          const over = here.slice(0, here.findIndex((e) => el.contains(e) || e.contains(el))).filter(isSolid);
          bar = bars.find((b) => !b.contains(el) && over.some((e) => b.contains(e)));
          if (!bar) return null;
        }
      }
      return bar;
    };
    const found = new Map();
    for (const way of bars.length ? [refs, refs.toReversed()] : []) {
      scrollTo(0, way === refs ? 0 : document.documentElement.scrollHeight);
      for (const ref of way) {
        const el = T.refs[ref];
        if (!el.isConnected || found.has(ref)) continue;
        el.focus();
        const bar = document.activeElement === el && barOn(el);
        if (bar) found.set(ref, T.ref(bar));
      }
    }
    T.blur();
    return [...found];
  };
  /** Inside a frame is another page, with an address of its own. */
  T.framed = (ref) => T.refs[ref].matches("iframe");

  /** How often Tab may stay in one element. A date has a stop for the day, the month, the year and the calendar. */
  T.patience = (ref) => (T.framed(ref) ? 60 : T.refs[ref].matches("input:is([type=date], [type=time], [type=month], [type=week], [type=datetime-local]), audio, video") ? 12 : 3);

  /** In a dialog or a menu, where Tab goes around instead of on. */
  T.enclosed = (ref) => !!T.refs[ref].closest('dialog,[role="dialog"],[role="alertdialog"],[role="menu"],[role="listbox"]');

  T.touches = (ref, { x, y, width, height }) => {
    const r = T.refs[ref].getBoundingClientRect();
    return r.left + scrollX < x + width && r.right + scrollX > x && r.top + scrollY < y + height && r.bottom + scrollY > y;
  };
  /** Things that can be turned on by pressing them, and are off now. */
  T.choices = () =>
    all('[aria-checked="false"],[aria-selected="false"],[aria-pressed="false"],[role="switch"],[role="checkbox"]')
      .filter((el) => shown(el) && !el.closest(OFF))
      .map(T.ref);
  T.popups = () => {
    const list = all(POPUPS).filter(shown);
    // A part of the component outside the example, such as a tooltip or a toast without a role.
    const portal = [...document.body.children].filter((el) => el.id !== "root" && window.trueline.mount).flatMap((el) => [el, ...el.querySelectorAll(`[data-slot="${T.name}"]`)]);
    for (const el of portal) if (el.dataset.slot === T.name && shown(el) && !list.some((p) => p.contains(el) || el.contains(p))) list.push(el);
    return list.map(T.ref);
  };
  T.snapshot = () => {
    const on = (name) => all(`[aria-${name}="true"]`).map(T.ref).join();
    const el = document.activeElement;
    const pointed = el?.getAttribute("aria-activedescendant");
    return {
      focus: T.ref((pointed && document.getElementById(pointed)) || el),
      clicks: T.clicks,
      calls: T.calls,
      checked: all('[aria-checked="true"],[aria-checked="mixed"],input:checked').map(T.ref).join(),
      pressed: on("pressed"),
      selected: on("selected"),
      expanded: on("expanded"),
      values: all("input,textarea,select,[aria-valuenow]").map((v) => v.getAttribute("aria-valuenow") ?? v.value).join("|"),
      popups: T.popups().join(),
    };
  };
  const frames = (n) => new Promise((done) => (n ? requestAnimationFrame(() => frames(n - 1).then(done)) : done()));
  /** Waits until something changed and stopped changing. Counts frames as well, because a busy machine draws fewer. */
  T.settle = async (before, limit) => {
    const start = performance.now();
    const old = JSON.stringify(before);
    let now = JSON.stringify(T.snapshot());
    for (let n = 0; now === old && (performance.now() - start < limit || n < limit / 20); n++) await frames(1), (now = JSON.stringify(T.snapshot()));
    for (let still = 0, n = 0; still < 2 && n < 30; n++) {
      await frames(1);
      const next = JSON.stringify(T.snapshot());
      still = next === now ? still + 1 : 0;
      now = next;
    }
    return JSON.parse(now);
  };
  T.idle = () => frames(2);
  /** The elements with the same role in the same group, in reading order. */
  T.peers = (ref) => {
    const el = T.refs[ref];
    const role = el.getAttribute("role") ?? el.localName;
    const group = el.closest('[role="menu"],[role="listbox"],[role="tablist"],[role="radiogroup"],[role="group"],[role="toolbar"],[data-cell]') ?? document;
    return all(role === el.localName ? role : `[role="${role}"]`, group).filter(shown).map((p) => ({ ref: T.ref(p), off: p.matches(OFF) }));
  };
  /** The first thing in an open layer that can be chosen. */
  T.item = (popup) => T.ref(all('[role="menuitem"],[role="option"],[role="menuitemcheckbox"],[role="menuitemradio"]', T.refs[popup]).find((el) => shown(el) && !el.matches(OFF)));
  T.follows = (a, b) => !!(T.refs[a].compareDocumentPosition(T.refs[b]) & Node.DOCUMENT_POSITION_FOLLOWING);
  T.inside = (ref, popup) => T.refs[popup]?.contains(T.refs[ref]) ?? false;
  T.guarded = () => document.activeElement?.matches(GUARD) ?? false;
  T.box = (ref) => box(T.refs[ref]);
  /** The same place in another rendering of the same example. */
  T.path = (ref) => {
    const steps = [];
    for (let el = T.refs[ref]; el && !el.dataset?.cell; el = el.parentElement) steps.unshift([...el.parentElement.children].indexOf(el));
    return steps;
  };
  T.at = (steps) => T.ref(steps.reduce((el, i) => el?.children[i], document.querySelector("[data-cell]")));

  /** The words that a screen reader connects to each invalid field. */
  T.invalid = () =>
    all('[aria-invalid="true"]')
      .filter((el) => el.checkVisibility())
      .map((el) => {
        const ids = `${el.getAttribute("aria-describedby") ?? ""} ${el.getAttribute("aria-errormessage") ?? ""}`.split(/\s+/).filter(Boolean);
        const text = ids.map((id) => document.getElementById(id)).filter((d) => d && shown(d)).map((d) => d.innerText.trim()).join(" ");
        return { el: T.ref(el), text };
      });
  /** What moves for ever or for long. Fading in place is not movement. */
  T.moving = () =>
    document.getAnimations().flatMap((a) => {
      const time = a.effect?.getComputedTiming();
      if (a.playState !== "running" || !(time?.endTime > 1000) || !a.effect.target) return [];
      const moves = a.effect.getKeyframes().some((k) => Object.keys(k).some((p) => !["offset", "computedOffset", "easing", "composite", "opacity", "color", "backgroundColor"].includes(p)));
      return moves ? [T.ref(a.effect.target)] : [];
    });
  T.still = (on) => {
    let style = document.getElementById("trueline-still");
    if (!on) return style?.remove();
    if (style) return;
    style = document.createElement("style");
    style.id = "trueline-still";
    style.textContent =
      "*,::before,::after{transition-duration:0s!important;transition-delay:0s!important;animation-duration:0s!important;animation-delay:0s!important;caret-color:transparent!important;scroll-behavior:auto!important}";
    document.head.append(style);
  };
})();
