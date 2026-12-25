---
name: trueline
description: Build or change anything people see in this app, such as pages, components, forms, colours, spacing and text styles. Use it before writing or editing interface code, and when a Trueline check fails.
---

# Building the interface with Trueline

The `AGENTS.md` section named Interface has the steps and the class names. `DESIGN.md` has the meaning of each token. This page has the rest.

## Order of work

{{4}}1. Look at the components of this app, and at `npx trueline add --list`. Those from Trueline have a contract in `design/contracts/`, and most have an example in `design/examples/`. Reuse before you build.
{{3}}1. Read the components that this app has. Reuse before you build.
{{4}}2. For something new, run `npx trueline new <name>` and follow the brief it prints.
{{4}}3. Write the component, then an example in `design/examples/<name>.tsx`.
4. Run `npx trueline check --changed --json`. Repeat until nothing has `"status": "new"`. When `fixedSinceBaseline` is more than 0, run `npx trueline check --write-baseline` too. That only takes out what is gone.
{{4}}5. Run `npx trueline check --render` for new components. It opens them in a browser and tries keys, focus, contrast, small screens and both themes.
5. Run `npx trueline check --url <address>` for a page that is running. It tests the page as it is at first, so add `--click <name>` with the button that opens a dialog, a menu or a tab. A page behind a sign-in needs `--session <file>`. An old page can have problems of its own: correct those in your part, and tell the person about the others.
6. Look at it yourself, also at 390 px and with every dialog open. Fill in the longest text that can come, such as two full names in one field, and see what an empty list and a failed request look like.
7. When you changed a component that other pages use, look at those pages too, and name them.

## Rules for components

{{rules}}

## Design

Advice from design teams and usability research. `npx trueline check` warns about part of it. Break it only when the brand or the person asks for that, and say so.

- **Two fonts at most:** one for headings and one for text, or one for both. A font for code comes on top.
- **Few sizes on one page,** with clear steps between them. No letters thinner than weight 400 below 24 px.
- **Text that people read** has at least 16 px and lines of 45 to 75 characters. It starts at the left. Centre only short pieces, and write no long text in capitals.
- **One main button** in each view and each dialog. The others are quieter.
- **One `h1`,** and no skipped heading levels. Choose the size with a text style, not with the level.
- **Mostly calm colours.** Keep the accent for what matters most on the page.
- **Space shows what belongs together.** Use the scale, and put more space above a heading than below it.
- **Motion is short,** and has a purpose. What moves by itself for more than 5 seconds needs a button to pause it.
- **Pictures show the real thing,** not stock photos of strangers. No carousel when a list will do.

## Reading a finding

`"status": "new"` makes the check fail, so correct it. `"status": "existing"` was there before Trueline: leave it, unless you are asked to clean up. A warning has no status and stops nothing. It shows where code could follow the design better.

| `fix.by` | What to do |
|---|---|
| `trueline` | `fix.replace` looks the same. Use it |
| `agent` | Read the code and decide, for example which status a green badge stands for |
| `person` | It changes the brand or the meaning. Give the person the options in `fix.options` and let them choose |

The words in `design/voice.yaml` are English, and texts in translation files are not checked. Follow the rules there by hand.

`npx trueline check` cannot see everything. Tell the person what still needs their eyes: whether alt text and labels make sense, the order of focus, and how it sounds in a screen reader.

## Changing the design

Change `design/tokens/semantic.json`, or the file in `design/tokens/modes/` for one mode, and run `npx trueline sync`. A token with `"contrast"` must stay readable on the colours it lists. `npx trueline tokens design/tokens.resolver.json` measures all of them.

For a whole new look, `npx trueline restyle <code>` takes a design from the editor on the website or the name of a preset, and changes values only. `npx trueline diff` lists what a change in the design does to colours, sizes and contrast. Put it in the merge request.
