import { Button } from "@/components/ui/button";
import { Callout, CalloutActions, CalloutDescription, type CalloutProps, CalloutTitle } from "@/components/ui/callout";

/** A message that belongs to this page and stays there. */
export default function Example(props: CalloutProps) {
  return (
    <Callout {...props}>
      <CalloutTitle>Sales open on 1 June</CalloutTitle>
      <CalloutDescription>Guests can see the event page until then, but they cannot buy tickets.</CalloutDescription>
    </Callout>
  );
}

/** One for each kind of news. The icon and the words say the same as the colour. */
export function Statuses() {
  return (
    <div className="flex flex-col gap-stack-md">
      <Callout status="success">
        <CalloutTitle>Payouts are set up</CalloutTitle>
        <CalloutDescription>The first one arrives two days after the event.</CalloutDescription>
      </Callout>
      <Callout status="warning">
        <CalloutTitle>12 tickets left</CalloutTitle>
        <CalloutDescription>Sales stop when they are gone.</CalloutDescription>
      </Callout>
      <Callout status="danger">
        <CalloutTitle>3 refunds failed</CalloutTitle>
        <CalloutDescription>The cards have expired. Ask the guests for another way to pay them back.</CalloutDescription>
      </Callout>
    </div>
  );
}

/** Says what to do next, when there is something to do. */
export function WithAction() {
  return (
    <Callout status="warning">
      <CalloutTitle>Confirm your bank account</CalloutTitle>
      <CalloutDescription>We cannot send you the ticket money before this is done.</CalloutDescription>
      <CalloutActions>
        <Button variant="secondary" size="sm">
          Confirm account
        </Button>
      </CalloutActions>
    </Callout>
  );
}

/** One line is enough when the message is short. */
export function OneLine() {
  return (
    <Callout>
      <CalloutDescription>Prices include the booking fee.</CalloutDescription>
    </Callout>
  );
}
