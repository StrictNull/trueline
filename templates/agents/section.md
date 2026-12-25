## Interface

Colours, sizes and fonts have names in `design/`. `DESIGN.md` says when to use what.

{{4}}1. **Look first.** Use what this app has, and look in other pages for a part that does the same. `npx trueline add --list` shows more, and `npx trueline add <name>` copies one in.
{{4}}2. **Nothing fits?** `npx trueline new <name>` writes a draft contract and prints a brief. Finish the contract, then write the component. A part that only one page uses needs no contract.
{{3}}1. **Look first.** Use a component that this app has before you build one, and look in other pages for a part that does the same. Trueline has none for Tailwind 3.
3. **Before you finish,** run `npx trueline check --changed --json` and fix everything with `"status": "new"`. When `fix.by` is `person`, show the options instead of choosing.

New code looks like the pages next to it. Where those break a rule that blocks, follow the rule and tell the person.

### Classes

A colour, size or text style that is not listed here does not exist, so do not guess. Raw values such as `{{color}}` and `p-[18px]` are violations{{size}}. Layout classes such as `flex`, steps such as `mt-4` and `h-7`, and the app's own classes are fine.

{{classes}}

{{3}}{{css}}
{{3}}
For words and capitals, follow `design/voice.yaml`.

To change a value, edit it in `design/tokens/semantic.json`, and in `design/tokens/modes/` where a mode has its own. Then run `npx trueline sync`. Never edit a generated file.
{{3}}The part of the stylesheet between `trueline:start` and `trueline:end` is generated too.
