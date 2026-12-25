# Contracts

A contract says what a component is without mentioning a framework: its parts, options, states, permitted tokens and accessibility behaviour. Agents write components from it, `trueline check` compares the result with it, and the docs are generated from it.

One YAML file per component. `button.yaml` is the reference. Put a sentence in double quotes when it stands inside `{ }` and has a comma or a colon, because YAML would split it there.

## Fields

| Field | Contents |
|---|---|
| `contract` | Format version, always `1` |
| `name` | Lower case with dashes. Same as the component's file name |
| `summary` | One or two sentences: what it is for, and when to use something else |
| `category` | `forms`, `actions`, `overlays`, `navigation`, `display` or `feedback` |
| `parts` | Every piece a person can see or a screen reader can meet. `root` is the outermost |
| `props` | Options with a fixed set of `values`, or `type: boolean`, `text` or `number`. Each has a `default` unless it is `required: true`, and a `description` when the name does not say it all |
| `states` | From: `rest`, `hover`, `focus`, `pressed`, `disabled`, `loading`, `checked`, `mixed`, `selected`, `open`, `closed`, `invalid`, `read-only`, `empty`, `expanded` |
| `tokens` | Per part, then per property: a token path, or one path per state. `{variant}` stands for the value of that prop |
| `accessibility` | `role`, `name`, `keys`, `focus`, `target`, `contrast` and anything specific, such as `loading` |
| `guidance` | `do` and `avoid`, each a list of short sentences |

## Rules

- No CSS, HTML element names, ARIA attribute names, class names, colours or pixel values. Write "gets its name from the label", not `aria-labelledby`. This keeps contracts usable for native platforms.
- Token paths must exist, for every value a placeholder can have. Paths under `primitive` are not allowed.
- Every colour the component uses is listed under `tokens`. A colour that is not listed is a violation in the component.
- Each foreground and background that meet are listed under `accessibility.contrast`, with a minimum of 4.5 for text and 3 for icons, control edges and focus rings.

## Property names under `tokens`

`background`, `color`, `border`, `border-width`, `radius`, `shadow`, `opacity`, `height`, `width`, `min-height`, `max-width`, `padding`, `gap`, `icon-size`, `text`, `transition`, `focus-ring`, `layer`, `blur`

## Roles and keys

`role` is one of: `button`, `link`, `textbox`, `checkbox`, `radio`, `radiogroup`, `switch`, `slider`, `spinbutton`, `combobox`, `listbox`, `menu`, `dialog`, `alertdialog`, `tablist`, `tooltip`, `table`, `status`, `alert`, `progressbar`, `navigation`, `region`, `group`, `separator`, `image`, `none`.

`keys` maps a key to what it does: `activate`, `toggle`, `open`, `close`, `next`, `previous`, `first`, `last`, `select`, `increase`, `decrease`. Key names follow the web standard: `Enter`, `Space`, `Escape`, `Tab`, `ArrowDown`, `Home`. `trueline check --render` presses each of them.
