import { ArrowRight, CalendarDays, MapPin } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardLink,
  CardMedia,
  CardTitle,
  type CardProps,
} from "@/components/ui/card";

/** A title, a short description, the content and what you can do with it. */
export default function Example(props: CardProps) {
  return (
    <Card className="max-w-96" {...props}>
      <CardHeader>
        <CardTitle>Payout details</CardTitle>
        <CardDescription>We pay ticket sales to this account every Monday.</CardDescription>
      </CardHeader>
      <CardContent>
        <dl className="flex flex-col gap-2">
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">Account</dt>
            <dd className="tabular-nums">1204 56 78901</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">Next payout</dt>
            <dd className="tabular-nums">24,350 kr</dd>
          </div>
        </dl>
      </CardContent>
      <CardFooter>
        <Button variant="secondary">Change account</Button>
      </CardFooter>
    </Card>
  );
}

/** The whole card is one link. The link is the title, and it grows to cover the card. */
export function AsLink() {
  return (
    <div className="grid gap-stack-md sm:grid-cols-2">
      <Card>
        <CardHeader>
          <CardTitle>
            <CardLink href="#winter-concert">Winter concert</CardLink>
          </CardTitle>
          <CardAction>
            <Badge status="success">On sale</Badge>
          </CardAction>
          <CardDescription>Friday 12 February at 19:00</CardDescription>
        </CardHeader>
        <CardContent className="tabular-nums text-muted-foreground">318 of 400 tickets sold</CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>
            <CardLink href="#spring-market">Spring market at the old railway station</CardLink>
          </CardTitle>
          <CardAction>
            <Badge>Draft</Badge>
          </CardAction>
          <CardDescription>Saturday 20 March at 10:00</CardDescription>
        </CardHeader>
        <CardContent className="tabular-nums text-muted-foreground">No tickets yet</CardContent>
      </Card>
    </div>
  );
}

/** The picture reaches the edges. The button in the footer works on its own, even though the card is a link. */
export function WithMedia() {
  return (
    <Card className="max-w-96">
      <CardMedia className="grid aspect-video place-items-center bg-info-subtle text-info-subtle-foreground">
        <CalendarDays aria-hidden className="size-icon-lg" />
      </CardMedia>
      <CardHeader>
        <CardTitle>
          <CardLink href="#harbour-run">Harbour run</CardLink>
        </CardTitle>
        <CardDescription className="flex items-center gap-inline-sm">
          <MapPin aria-hidden className="size-icon-sm shrink-0" />
          Harbour square, gate 2
        </CardDescription>
      </CardHeader>
      <CardFooter className="justify-between">
        <span className="tabular-nums">From 250 kr</span>
        <Button size="sm" variant="secondary">
          Copy link
        </Button>
      </CardFooter>
    </Card>
  );
}

/** A quiet card for help or a side note. It has no shadow, so it stays behind the others. */
export function Sunken() {
  return (
    <Card variant="sunken" className="max-w-96">
      <CardHeader>
        <CardTitle>Selling at the door</CardTitle>
        <CardDescription>Open the app on a phone to sell and scan tickets at the same time.</CardDescription>
      </CardHeader>
      <CardFooter>
        <Button variant="ghost" className="-ms-inset-md">
          Read the guide
          <ArrowRight aria-hidden className="rtl:-scale-x-100" />
        </Button>
      </CardFooter>
    </Card>
  );
}
