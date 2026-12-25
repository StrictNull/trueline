let host: HTMLElement | undefined;
let closing: Event | undefined;

/**
 * Where popups open. Usually that is the end of the page. A dialog of another library keeps clicks and focus inside it, so a
 * popup that is opened from there goes in that dialog.
 */
export const popupHome = {
  get current() {
    const dialog = document.activeElement?.closest<HTMLElement>("dialog, [role=dialog], [role=alertdialog]");
    // Base UI knows its own dialogs.
    if (!dialog || dialog.closest("[data-base-ui-portal]")) return null;
    if (!host) window.addEventListener("keydown", keepHostOpen, true);
    host = dialog;
    return dialog;
  },
};

/** Escape closes the popup. Other libraries would close their dialog too, but not with a key that is dealt with. */
function keepHostOpen(event: KeyboardEvent) {
  if (event.key !== "Escape" || !host?.querySelector("[data-base-ui-portal] [data-open]")) return;
  closing = event;
  event.preventDefault();
}

/** The other way around: whether a popup of another library, on top of our dialog, has closed with this key. */
export function closedAnother(event: Event) {
  return "key" in event && event.key === "Escape" && event.defaultPrevented && event !== closing;
}
