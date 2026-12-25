<!-- trueline:start -->
## Interface

Colours, sizes and fonts have names in `design/`. `DESIGN.md` says when to use what.

1. **Look first.** Use what this app has, and look in other pages for a part that does the same. `npx trueline add --list` shows more, and `npx trueline add <name>` copies one in.
2. **Nothing fits?** `npx trueline new <name>` writes a draft contract and prints a brief. Finish the contract, then write the component. A part that only one page uses needs no contract.
3. **Before you finish,** run `npx trueline check --changed --json` and fix everything with `"status": "new"`. When `fix.by` is `person`, show the options instead of choosing.

New code looks like the pages next to it. Where those break a rule that blocks, follow the rule and tell the person.

### Classes

A colour, size or text style that is not listed here does not exist, so do not guess. Raw values such as `bg-blue-600` and `p-[18px]` are violations, and `text-sm font-medium` is a warning. Layout classes such as `flex`, steps such as `mt-4` and `h-7`, and the app's own classes are fine.

| For | Classes |
|---|---|
| Surface | `bg-{field,inverse,popover,background,card,scrim,selected,muted}` |
| Text colour | `text-{foreground,disabled-foreground,link,link-visited,muted-foreground,inverse-foreground,popover-foreground,card-foreground,selected-foreground}` |
| Action | `bg-{destructive,ghost,primary,secondary}` |
| Text on an action | `text-{destructive-foreground,ghost-foreground,primary-foreground,secondary-foreground}` |
| Action, on `hover:` | `bg-{destructive-hover,accent,primary-hover,secondary-hover}` |
| Action, on `active:` | `bg-{destructive-pressed,accent-pressed,primary-pressed,secondary-pressed}` |
| Everything on those two | `text-{destructive-hover-foreground,accent-foreground,primary-hover-foreground,secondary-hover-foreground}` |
| Edge of an action | `border-{destructive-border,ghost-border,primary-border,secondary-border}` |
| Status, tinted | `bg-{danger-subtle,info-subtle,success-subtle,warning-subtle}` |
| Text on tinted status or on the page | `text-{danger-subtle-foreground,info-subtle-foreground,success-subtle-foreground,warning-subtle-foreground}` |
| Edge of tinted status, where the app gives it one | `border-{danger-border,info-border,success-border,warning-border}` |
| Status, strong, also as `border-` | `bg-{danger,info,success,warning}` |
| Text on strong status | `text-{danger-foreground,info-foreground,success-foreground,warning-foreground}` |
| Line, where `border-input` is the edge of a control | `border-{input,border,border-strong}` |
| Mark of what is chosen, also as `border-`, and of progress | `bg-marker` |
| Focus and selected text | `outline-{ring,ring-offset}` `bg-selection` `text-selection-foreground` |
| Sidebar | `bg-{sidebar-accent,sidebar,sidebar-primary}` `text-sidebar-{accent-foreground,foreground,primary-foreground}` `border-sidebar-border` `outline-sidebar-ring` |
| Chart, in this order | `bg-chart-{1,2,3,4,5,6,7,8,negative,positive}` `border-chart-{axis,grid}` |
| Text style, which sets size, weight and line height | `text-{body-lg,body-md,body-sm,caption-md,code-md,display-lg,display-md,heading-md,heading-sm,label-lg,label-md,label-sm,title-lg,title-md}` |
| Font, which a text style already sets | `font-{body,heading,mono,sans,serif,bold,medium,regular,semibold}` `tracking-{caps,normal,tight,wide}` |
| Height of a control, smallest target | `h-control-{lg,md,sm}` `min-h-target-{min,touch}` |
| Icon | `size-icon-{lg,md,sm}` |
| Padding, also as `px-` and `py-` | `p-{inset-card,inset-cell,inset-lg,inset-md,inset-sm,gutter,section}` |
| Space between things, `stack` down and `inline` across | `gap-{inline-md,inline-sm,stack-lg,stack-md,stack-sm,gutter,section}` |
| Width | `max-w-{content,form,reading,wide}` |
| Corner and line width | `rounded-{card,control,full,lg,md,overlay,sm,xl}` `outline-focus` `border-{thick,thin}` |
| Motion | `duration-{fast,instant,normal,slow}` `ease-{emphasized,enter,exit,standard}` `transition-{control,overlay}` |
| Shadow, blur, opacity and layer | `blur-{lg,md,sm}` `z-{dropdown,modal,overlay,sticky,toast,tooltip}` `opacity-{disabled,scrim}` `shadow-{inset,modal,overlay,raised}` |

For words and capitals, follow `design/voice.yaml`.

To change a value, edit it in `design/tokens/semantic.json`, and in `design/tokens/modes/` where a mode has its own. Then run `npx trueline sync`. Never edit a generated file.
<!-- trueline:end -->
