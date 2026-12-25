# React and Tailwind 4

Components for the contracts in `/contracts`. `trueline add button` copies the component, its contract and its example into a project, where they belong to the project.

```text
components/button.tsx   the component
examples/button.tsx     how it is used: for the docs, for agents and for `trueline check --render`
popups.ts               where popups open. It ends up in the class helper of a project, next to `cn`
test/                   what the components do in a form and in dialogs of other libraries: `bun run test`
blocks/settings.tsx     a whole page made of the components: for the preview in the editor
```

`button` is the reference. Read its three files before writing another component.

## Conventions

**Imports.** `@trueline/cn` is the class helper and `@trueline/ui/<name>` another component. `trueline add` rewrites both to the project's own paths. The only packages allowed are `react`, `@base-ui/react`, `class-variance-authority` and `lucide-react`.

**Behaviour comes from Base UI.** Its reference is in `node_modules/@base-ui/react/docs/react/components`. Never rebuild focus handling, keyboard support or ARIA by hand when Base UI has it. Plain elements are right for things without behaviour, such as a card.

**Popups.** Every `Portal` gets `container={popupHome}`, or the popup is dead inside a dialog of another library. A dialog also asks `closedAnother` before it closes, so Escape in a menu of another library does not close both.

**Structure.** Named function exports, no default export. The root has `data-slot="<name>"` and every other part `data-slot="<name>-<part>"`, with the part names from the contract. Add `"use client"` when the file uses hooks, event handlers or Base UI.

**Props.** Contract props keep their name in camel case: `icon-only` becomes `iconOnly`. Options with values go through `cva`, using the same names for the variants. Everything else is passed on to the root, and `className` is always accepted and merged last with `cn`.

**Types.** `bun run types` has the strict settings on that projects use, because the files have to compile there too. An optional prop that goes on to another component as it is, such as `min` from a date picker to its calendar, says `| undefined` in its type.

**A control from elsewhere** goes in a `FieldControl`. The controls here know the field around them by themselves.

**Classes.** Only names that come from tokens. The full list is in `design/trueline.css` of a project, or run `cargo run -p trueline-export --example show -- css`.

| For | Write | Not |
|---|---|---|
| Colour | `bg-primary`, `text-muted-foreground`, `border-input` | `bg-blue-600`, `text-white`, `bg-[#123456]` |
| Text | `text-label-md`, `text-body-sm`, `text-title-md` | `text-sm font-medium` |
| Height of controls | `h-control-md` | `h-10` |
| Icons | `size-icon-md` | `size-4` |
| Space | `px-inset-md`, `gap-inline-sm`, `gap-stack-md`, `p-inset-card` | `px-3.5`, `p-[18px]` |
| Corners | `rounded-control`, `rounded-card`, `rounded-overlay`, `rounded-full` | `rounded-md` |
| Lines | `border border-thin border-input`, one side: `border-b-thin border-border` | `border-2`, `border-b border-thin` (draws all four sides) |
| Elevation | `shadow-raised`, `shadow-overlay`, `shadow-modal` | `shadow-lg` |
| Layers | `z-dropdown`, `z-modal`, `z-toast` | `z-50` |
| Motion | `transition-control`, `transition-overlay`, `duration-fast`, `ease-standard` | `transition-all duration-200` |

Plain layout classes such as `flex`, `grid`, `w-full`, `gap-2` and `mt-4` are fine. Arbitrary values in brackets are not, except for `calc()` and variables that Base UI provides, such as `w-(--anchor-width)`.

**Left and right.** Use logical classes so right-to-left works: `ps-`, `pe-`, `ms-`, `me-`, `start-`, `end-`, `text-start`, `rounded-s-`, `border-e`. Icons that point somewhere get `rtl:-scale-x-100`. A right-to-left app is wrapped in `<DirectionProvider direction="rtl">` from `@base-ui/react/direction-provider`, or the arrow keys and submenus go the wrong way.

**Focus.** Always `outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid`. An outline stays visible in Windows high contrast mode, a shadow does not. Inputs use `outline-offset-0`.

**States.** Every state in the contract has a class: `hover:`, `active:` for pressed, `focus-visible:`, `disabled:` or `data-disabled:`, `data-checked:`, `data-open:`, `aria-invalid:` and so on. Disabled uses `opacity-disabled`. No state is shown by colour alone: a checked box has a tick, an invalid field has text.

**Motion.** Opening and closing use `transition-overlay` with `data-starting-style:` and `data-ending-style:`. With reduced motion the durations become zero by themselves, so nothing extra is needed. Something that loops gets `motion-reduce:animate-none`.

**Touch.** Controls get `pointer-coarse:min-h-target-touch`. A small control, such as a checkbox, gets a larger invisible hit area with `after:absolute after:-inset-2`.

**Text.** No fixed text inside a component, because it could not be translated. A name that must exist, such as for a close button, is a prop with an English default.

**Comments.** Only where the reason is not visible in the code.

## Examples

```tsx
import { Button, type ButtonProps } from "@trueline/ui/button";

/** Shown first in the docs, and rendered with every combination of the contract's props. */
export default function Example(props: ButtonProps) {
  return <Button {...props}>Save changes</Button>;
}

/** Every other export is one more example. The comment becomes its description. */
export function WithIcon() { … }
```

The default export takes the contract's props and shows the component the way a product would use it: with a real label, inside a field if it needs one. Overlays are shown closed, with the trigger that opens them. Two to four extra examples show the parts of the component a person would otherwise have to look up. Use plain, believable content from one product: a small ticketing tool with events, orders and guests.
