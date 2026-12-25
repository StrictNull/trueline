// Our popups in dialogs of others, and popups of others in our dialog. See dialogs.test.mjs.
import "../lab/styles.css";
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { createRoot } from "react-dom/client";
import { AlertDialog, AlertDialogCancel, AlertDialogContent, AlertDialogTitle, AlertDialogTrigger } from "@trueline/ui/alert-dialog";
import { Combobox, ComboboxContent, ComboboxInput, ComboboxItem } from "@trueline/ui/combobox";
import { DatePicker } from "@trueline/ui/date-picker";
import { Dialog, DialogClose, DialogContent, DialogTitle, DialogTrigger } from "@trueline/ui/dialog";
import { Field, FieldLabel } from "@trueline/ui/field";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@trueline/ui/menu";
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from "@trueline/ui/popover";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@trueline/ui/select";

const guests = [{ value: "1", label: "Amina Yusuf" }, { value: "2", label: "Erik Solberg" }];
const places = { email: "By email", door: "At the door" };

function Order() {
  const [did, setDid] = useState("");
  return (
    <div style={{ display: "grid", gap: 16, width: 360 }}>
      <Field>
        <FieldLabel>Delivery</FieldLabel>
        <Select items={places}>
          <SelectTrigger><SelectValue placeholder="Choose" /></SelectTrigger>
          <SelectContent>{Object.entries(places).map(([value, label]) => <SelectItem key={value} value={value}>{label}</SelectItem>)}</SelectContent>
        </Select>
      </Field>
      <Field>
        <FieldLabel>Guest</FieldLabel>
        <Combobox items={guests}>
          <ComboboxInput />
          <ComboboxContent empty="Nobody">{(guest) => <ComboboxItem key={guest.value} value={guest}>{guest.label}</ComboboxItem>}</ComboboxContent>
        </Combobox>
      </Field>
      <Field>
        <FieldLabel>Day</FieldLabel>
        <DatePicker />
      </Field>
      <Menu>
        <MenuTrigger>More</MenuTrigger>
        <MenuContent><MenuItem onClick={() => setDid("refunded")}>Refund</MenuItem></MenuContent>
      </Menu>
      <Popover>
        <PopoverTrigger>Note</PopoverTrigger>
        <PopoverContent><PopoverTitle>Note</PopoverTitle><input aria-label="Text" /></PopoverContent>
      </Popover>
      <AlertDialog>
        <AlertDialogTrigger>Cancel the order</AlertDialogTrigger>
        <AlertDialogContent>
          <AlertDialogTitle>Cancel the order?</AlertDialogTitle>
          <AlertDialogCancel onClick={() => setDid("kept")}>Keep it</AlertDialogCancel>
        </AlertDialogContent>
      </AlertDialog>
      <output>{did}</output>
    </div>
  );
}

const middle = { position: "fixed", left: "50%", top: "50%", transform: "translate(-50%, -50%)", padding: 24, background: "white", zIndex: 50 };

/** The dialog of the browser makes everything outside it dead. */
function Native() {
  const dialog = useRef(null);
  return (
    <>
      <button type="button" onClick={() => dialog.current.showModal()}>Native</button>
      <dialog ref={dialog} aria-label="Native" style={{ margin: "auto", padding: 24 }}><Order /></dialog>
    </>
  );
}

/** What many libraries do: no clicks and no focus outside, and Escape closes unless somebody has dealt with it. */
function Trap() {
  const [open, setOpen] = useState(false);
  const dialog = useRef(null);
  useEffect(() => {
    if (!open) return;
    let last = dialog.current;
    const back = (event) => (dialog.current.contains(event.target) ? (last = event.target) : last.focus());
    const close = (event) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      setOpen(false);
    };
    dialog.current.focus();
    document.body.style.pointerEvents = "none";
    document.addEventListener("focusin", back);
    document.addEventListener("keydown", close, true);
    return () => {
      document.body.style.pointerEvents = "";
      document.removeEventListener("focusin", back);
      document.removeEventListener("keydown", close, true);
    };
  }, [open]);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>Trap</button>
      {open && createPortal(<div ref={dialog} role="dialog" aria-label="Trap" tabIndex={-1} style={{ ...middle, pointerEvents: "auto" }}><Order /></div>, document.body)}
    </>
  );
}

/** A list of another library: at the end of the page, takes the focus, and closes with Escape before anyone else hears of it. */
function OtherList() {
  const [open, setOpen] = useState(false);
  const list = useRef(null);
  useEffect(() => {
    if (!open) return;
    const close = (event) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      setOpen(false);
    };
    list.current.focus();
    document.addEventListener("keydown", close, true);
    return () => document.removeEventListener("keydown", close, true);
  }, [open]);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>Other list</button>
      {open && createPortal(<div ref={list} role="listbox" aria-label="Other" tabIndex={-1} style={{ ...middle, zIndex: 5000 }}>Items</div>, document.body)}
    </>
  );
}

createRoot(document.getElementById("root")).render(
  <>
    <Native />
    <Trap />
    <Dialog>
      <DialogTrigger>Ours</DialogTrigger>
      <DialogContent>
        <DialogTitle>Ours</DialogTitle>
        <Order />
        <OtherList />
        {/* The link of a router stops the browser from loading the page. */}
        <DialogClose nativeButton={false} render={<a href="/next" onClick={(event) => event.preventDefault()}>Next page</a>} />
      </DialogContent>
    </Dialog>
  </>,
);
