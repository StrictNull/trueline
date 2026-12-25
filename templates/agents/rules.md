{{3}}- **Behaviour comes from a library** that the app has, such as Radix UI, or from the browser, as in `<dialog>` and `<select>`. That is focus, keyboard and roles. Do not rebuild it by hand. Things without behaviour, such as a card, are plain elements.
{{4}}- **Behaviour comes from a library,** or from the browser, as in `<dialog>` and `<select>`. That is focus, keyboard and roles. Do not rebuild it by hand. The components of Trueline use Base UI (`@base-ui/react`). Components that use another one, such as Radix UI, keep it. Things without behaviour, such as a card, are plain elements.
- **A button that opens a dialog says so.** The trigger of a library does it. Without one, add `aria-haspopup="dialog"`.
{{3}}- **Focus never gets lost.** When a dialog closes, it goes back to what opened it. When your code opens the dialog, and not a trigger, say where it goes, such as with `onCloseAutoFocus` of Radix UI. A field that waits for an answer gets `readOnly`, because focus leaves a field that becomes `disabled`.
{{4}}- **Focus never gets lost.** When a dialog closes, it goes back to what opened it. When your code opens the dialog, and not a trigger, say where it goes: `finalFocus` with Base UI, `onCloseAutoFocus` with Radix UI. A field that waits for an answer gets `readOnly`, because focus leaves a field that becomes `disabled`.
- **Red is for the last step.** In a list, a menu or next to a main button, deleting is a quiet button with the word on it. The button that confirms it is the red one, `bg-destructive`.
{{4}}- **What can be pressed has a pointer.** Tailwind 4 gives a plain `<button>` an arrow, so add `cursor-pointer` when the other buttons of the app have it.
{{3}}- **Every state has a class:** `hover:`, `active:`, `focus-visible:`, `disabled:`, `data-[state=checked]:`, `aria-[invalid=true]:`. Never show a state by colour alone. Add an icon or text.
{{4}}- **Every state in the contract has a class:** `hover:`, `active:`, `focus-visible:`, `data-disabled:`, `data-checked:`, `aria-invalid:`. With Radix UI it is `data-[state=checked]:`. Never show a state by colour alone. Add an icon or text.
{{3}}- **Focus is always visible:** `outline-none focus-visible:outline focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring`.
{{4}}- **Focus is always visible:** `outline-none focus-visible:outline-focus focus-visible:outline-offset-2 focus-visible:outline-ring focus-visible:outline-solid`.
- **Every control has a name.** An icon-only button gets `aria-label`. Every field has a label that stays visible, so not only a placeholder.
{{3}}- **Controls are easy to hit:** at least 24 by 24 px, and `[@media(pointer:coarse)]:min-h-target-touch` for touch.
{{4}}- **Controls are easy to hit:** at least 24 by 24 px, and `pointer-coarse:min-h-target-touch` for touch.
- **Use start and end, not left and right:** `ms-4`, `ps-4`, `text-start`. Then right-to-left languages work.
- **Motion** uses `transition-control` or `transition-overlay`, which respect the reduced motion setting. Something that loops also gets `motion-reduce:animate-none`.
{{3}}- **Structure:** named exports, and `className` merged last with `cn`.
{{4}}- **Structure:** named exports, `data-slot="<name>"` on the root and `data-slot="<name>-<part>"` on parts, and `className` merged last with `cn`.
- **No fixed text inside a component,** because it could not be translated.
