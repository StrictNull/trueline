import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";

/** The title asks the question, and the buttons answer it. Focus starts on the safe one. */
export default function Example() {
  return (
    <AlertDialog>
      <AlertDialogTrigger render={<Button variant="danger" />}>Delete event</AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogTitle>Delete Summer festival?</AlertDialogTitle>
        <AlertDialogDescription>
          The event page and its 214 guests are deleted. Orders stay in your reports. This cannot be undone.
        </AlertDialogDescription>
        <AlertDialogFooter>
          <AlertDialogCancel>Keep event</AlertDialogCancel>
          <AlertDialogAction>Delete event</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

/** Waits for the server. The dialog stays open, so it can say what went wrong. */
export function Waiting() {
  const [open, setOpen] = useState(false);
  const [working, setWorking] = useState(false);
  return (
    <AlertDialog open={open} onOpenChange={setOpen}>
      <AlertDialogTrigger render={<Button variant="secondary" />}>Refund all orders</AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogTitle>Refund all 86 orders?</AlertDialogTitle>
        <AlertDialogDescription>Guests get 43,000 kr back, and their tickets stop working.</AlertDialogDescription>
        <AlertDialogFooter>
          <AlertDialogCancel disabled={working}>Keep orders</AlertDialogCancel>
          <Button
            variant="danger"
            loading={working}
            onClick={() => {
              setWorking(true);
              setTimeout(() => {
                setWorking(false);
                setOpen(false);
              }, 1200);
            }}
          >
            Refund orders
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

/** Asks before work is lost. Leaving is dangerous here, so staying is the safe choice. */
export function UnsavedChanges() {
  return (
    <AlertDialog>
      <AlertDialogTrigger render={<Button variant="secondary" />}>Leave page</AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogTitle>Leave without saving?</AlertDialogTitle>
        <AlertDialogDescription>Your changes to the ticket prices are lost.</AlertDialogDescription>
        <AlertDialogFooter>
          <AlertDialogCancel>Stay here</AlertDialogCancel>
          <AlertDialogAction>Leave page</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
