# Render checks

Opens components and pages in a real browser and tests what cannot be seen in source code: contrast as it is drawn, keyboard focus, what a screen reader gets, sizes, and what happens on a small screen. `trueline check --render` runs it.

```bash
cd render && bun install && npx playwright install chromium
node render/index.mjs input.json
```

Needs Node 22 or newer. It starts one browser, no server, and leaves nothing behind in the app's folder.

| Exit code | Meaning |
|---|---|
| 0 | It ran. The result is JSON on a line of its own on stdout, with or without findings. What the packages of the app print can be in front of it |
| 2 | It could not run. The reason is on stderr, and stdout is empty |

It never decides whether a check fails. The command does that from `level`.

## Input

```json
{
  "app": "/path/to/app",
  "components": [
    {
      "name": "button",
      "path": "src/components/ui/button.tsx",
      "example": "design/examples/button.tsx",
      "contract": { "contract": 1, "name": "button", "parts": {}, "props": {}, "states": [], "accessibility": {} }
    }
  ],
  "modes": ["light", "dark", { "name": "brand-b", "selector": "[data-brand='b']" }],
  "css": "src/styles/app.css",
  "urls": ["http://localhost:5173/"]
}
```

| Field | Contents |
|---|---|
| `app` | Folder of the app. Required, also when only addresses are tested |
| `components` | `path` and `example` are relative to `app`. `contract` is the contract file turned into JSON without changing anything |
| `modes` | Left out: all of the modes below. A mode of the project's own has a `selector` with classes or attributes, as in the resolver file. Of `.dark .brand-b`, the last part goes on the body |
| `css` | The stylesheet that loads Tailwind, relative to `app`. Left out: the first one found from the top of the app. The command names the one that also loads the tokens |
| `urls` | Pages that are already running. When one of them opens another page, such as a sign-in, the run stops and says so |
| `click` | Names of buttons, links and tabs to click on in each of the `urls`, in this order. What opens is tested with the page |
| `session` | A file with the cookies and the local storage of somebody who is signed in, for the `urls`. `npx playwright open --save-storage=<file> <address>` writes one |

An example file has a default export that shows the component once and passes its props on to it. Contract options arrive in camel case, so `icon-only` is `iconOnly`. Other exported components are more examples, such as one with an error.

The app's own Vite setup builds the examples when there is one, with its aliases and with the plugins that build components: React, Tailwind, and every plugin that only changes files that somebody imports. Any other plugin is left out, because it can do more when Vite starts or ends, such as set up a database, upload files or render a whole site. When an example needs one of those, the finding names them. An app without Vite gets one from this package, with Tailwind, or with the app's PostCSS setup when it has that.

## Output

```json
{
  "findings": [
    {
      "rule": "focus-visible",
      "level": "block",
      "status": "new",
      "file": "src/components/ui/button.tsx",
      "line": 46,
      "column": 7,
      "found": "button",
      "message": "The mark for keyboard focus differs 2.45:1 from what was there before and needs 3:1. Seen with loading.",
      "wcag": "1.4.11 AA",
      "fix": { "by": "agent" }
    }
  ],
  "tested": [
    {
      "name": "button",
      "modes": ["light", "dark"],
      "combinations": { "tested": 96, "total": 96 },
      "examples": 3,
      "checks": { "axe": 34, "contrast": 148, "focus-visible": 22 },
      "skipped": [{ "check": "invalid-state", "reason": "No example shows it." }]
    }
  ],
  "seconds": 24.1
}
```

`findings` have the same fields as those of the source checker.

- `status` is always `new`. The baseline is the command's work.
- `modes` has the modes it was seen in. It is left out when a mode has nothing to do with it. The command turns what is only seen in a theme that nothing in the app turns on into a warning.
- `colors` has the two colours of each place, when the finding is about contrast and nothing else. The command compares them with the pairs that are known in the tokens, and counts those as known.
- `file` and `line` point at the part, found by its `data-slot`. Without one it is line 1 of the component. For an address, `file` is the address and `line` is 1.
- `found` names the part and what is wrong with it. It has no measurements that change between runs, except the two colours of a contrast finding.
- `wcag` can be missing, and can name more than one criterion: `"1.3.1 A, 4.1.2 A"`.
- `fix.by` is `person` for colours and `agent` for the rest. There are no ready-made replacements.
- The same defect in several places, options or modes is one finding. The message says where it was seen, or nothing when it was everywhere.

`tested` has one entry for each component and address, also when nothing was found. `checks` counts what was measured. A check that is not in it was not done, so **show `skipped` and an empty `checks` to people**: no findings and nothing tested are not the same. `combinations.leftOut` says in words what was left out.

## Modes

| Mode | On the root element | What the browser reports |
|---|---|---|
| `light` | | light |
| `dark` | `class="dark" data-theme="dark"` | dark |
| `more-contrast` | `data-contrast="more"` | more contrast |
| `compact` | `data-density="compact"` | |
| `right-to-left` | `dir="rtl"` | |
| `reduced-motion` | `data-motion="reduced"` | less motion |
| `forced-colors` | | forced colours |

`light` is the page as it is. In a design that starts dark that is the dark theme, and the command gives the light one the name `light-theme`.

Components show every combination of their options in `light`, `dark` and the project's own modes, up to 120. In `more-contrast` and `compact` they show the default and one changed option at a time. Behaviour is tested in `light`.

## Rules

| Rule | Level | WCAG | What it says |
|---|---|---|---|
| `render-error` | block | | The example cannot be built, stops with an error, or has no default export |
| `contract-role` | block | 4.1.2 | The browser finds another role than the contract promises |
| `contract-keys` | block | 2.1.1 | A key does not do what the contract says |
| `control-name` | block | 4.1.2 | A control has no name |
| `field-label` | block | 4.1.2 | A field has no label |
| `image-alt` | block | 1.1.1 | An image has no text |
| `axe` | block | the rule's own | Any other A or AA rule of axe-core. `found` ends with its name |
| `contrast-text` | block | 1.4.3 | Text, also hovered, pressed and in an open layer |
| `contrast-ui` | block | 1.4.11 | Icons, edges and the pairs in the contract that are not text |
| `focus-visible` | block, warn | 2.4.7, 1.4.11, 2.4.11, 2.4.13 | Nothing changes with focus, or less than 3:1, or only 1 px. A faint ring next to a thin line that stands out counts as faint. Warns for a field that still has its text cursor, and for a 1 px ring on a page. On a page also: focus goes outside the screen, or completely under a bar that stays in place, on the way through the page or back, and at 200% zoom |
| `focus-trap` | block | 2.1.2 | Tab does not get past it |
| `focus-start` | block | 2.4.3 | Focus does not go into what was opened |
| `focus-inside` | block | 2.4.3 | Focus leaves a dialog that is still open |
| `focus-return` | block | 2.4.3 | Focus does not go back after Escape |
| `page-behind` | block | 1.3.1 | The page behind a dialog can still be read |
| `tab-order` | block | 2.4.3 | A positive `tabindex` on a page |
| `target-size` | block, warn | 2.5.8, 2.5.5 | Smaller than 24 by 24 px with something close to it. Warns for a component that only passes with empty space around it, and when the contract promises a size for touch and it is less than 44 px high |
| `disabled-state`, `loading-state`, `read-only-state` | block | 4.1.2 and others | It can still be used, is not announced, loses focus or its name, or changes size |
| `invalid-state` | block | 3.3.1 | No text says what is wrong |
| `reflow` | block, warn | 1.4.10 | 320 px wide: sideways scrolling, text that is cut off or overlaps. Warns for text shortened with dots |
| `zoom` | block, warn | 1.4.4 | The same at 200% |
| `text-spacing` | block, warn | 1.4.12 | The same with wider spacing |
| `right-to-left` | warn | | Something stays on the side it was on |
| `forced-colors` | block, warn | 1.4.11, 1.4.1 | No edge left, or on and off look the same. Warns for a button without an edge |
| `reduced-motion` | warn | 2.3.3 | Something keeps moving |

An address gets the rules of axe-core, with text contrast, in every mode, and `focus-visible`, `focus-trap`, `tab-order`, `target-size`, `reflow`, `zoom` and `text-spacing` in `light`. Focus is followed for the first 300 stops. The mark for it is measured on five of each kind, such as the links of a menu, and on 80 at most.

## When it is not sure

A check that cannot be sure says nothing, or warns.

- Text on a picture or a gradient is measured on the screen. When only a part of it is too weak, it is in `skipped`, to judge by eye. The background there is never quite the same twice, so nearly equal ones are one finding.
- An edge or an icon counts as too weak only when the screenshot shows the same as the calculation.
- Layout is compared with a wide screen first. Text that is shortened, overlaps or sticks out there as well is not reported. Text that is cut off always is, and so is something that reaches past the side of that screen.
- What is hidden from screen readers is treated as decoration by the layout checks.
- People cannot scroll in a box with `overflow: hidden`, and the browser and these checks can. Layout is measured with such boxes as they were when the page was ready.
- When Tab goes around in a part of a page that is not a dialog, `skipped` says where it turned back, because the rest was not tested.
- What an option such as `disabled` keeps from opening is not a finding.

## Exceptions

Something can be wrong on purpose, such as an example of text that is hard to read. Write the rule and the reason on the element. Everything inside it is left out for that rule:

```html
<div data-trueline-allow="contrast-text: Shows what too little contrast looks like.">
```

It is listed in `skipped` with the reason. Without a reason it does not count. It works for findings about an element, and not for those about the page as a whole.

## What it does not test

- Real screen readers, Safari, Firefox and the high contrast themes of Windows. Forced colours are what Chromium imitates.
- Whether words, labels and error messages make sense.
- Layers on a page that have to be opened first, unless `click` opens them, and pages behind a sign-in when there is no `session`.
- On an address: the contrast of icons and edges, hovered and pressed colours, and keys inside widgets.

No findings means that the checks above found nothing. It does not mean that all of WCAG is met.

## Working on it

```bash
npm test                                          # about a minute and a half
TRUELINE_DEBUG=1 node render/index.mjs input.json # time for each part, and full errors
```

Every check has an example in `test/` that it must catch and a correct one that it must leave alone. Components are in `test/app/src/cases.jsx` and pages in `test/pages.test.mjs`. A false alarm becomes a new correct example before it is fixed.

| File | Contents |
|---|---|
| `index.mjs` | Input, output, and the pages that work next to each other |
| `lib/build.mjs` | Builds the examples in memory |
| `lib/harness.js`, `lib/in-page.js` | Run in the browser |
| `lib/stage.mjs` | One browser page: modes, keys, screenshots, the accessibility tree |
| `lib/component.mjs`, `lib/address.mjs` | What is tested for a component and for an address |
| `lib/look.mjs`, `lib/behave.mjs` | The checks: what is measured, and what is pressed |
| `lib/png.mjs` | Compares pictures and colours |
| `lib/report.mjs` | Findings and what was tested |
