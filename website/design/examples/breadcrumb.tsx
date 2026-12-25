import { House } from "lucide-react";
import type { ComponentProps } from "react";
import { Breadcrumb, BreadcrumbItem, BreadcrumbLink, BreadcrumbPage } from "@/components/ui/breadcrumb";

/** Shows where this page is, and gives a way back up. */
export default function Example(props: ComponentProps<typeof Breadcrumb>) {
  return (
    <Breadcrumb {...props}>
      <BreadcrumbItem>
        <BreadcrumbLink href="#events">Events</BreadcrumbLink>
      </BreadcrumbItem>
      <BreadcrumbItem>
        <BreadcrumbLink href="#winter-concert">Winter concert</BreadcrumbLink>
      </BreadcrumbItem>
      <BreadcrumbItem>
        <BreadcrumbPage>Order 1042</BreadcrumbPage>
      </BreadcrumbItem>
    </Breadcrumb>
  );
}

/** An icon for the top page needs a name. */
export function WithIcon() {
  return (
    <Breadcrumb aria-label="Where you are">
      <BreadcrumbItem>
        <BreadcrumbLink href="#home" aria-label="Home" className="min-w-target-min justify-center">
          <House aria-hidden />
        </BreadcrumbLink>
      </BreadcrumbItem>
      <BreadcrumbItem>
        <BreadcrumbLink href="#guests">Guests</BreadcrumbLink>
      </BreadcrumbItem>
      <BreadcrumbItem>
        <BreadcrumbPage>Ingrid Solheim</BreadcrumbPage>
      </BreadcrumbItem>
    </Breadcrumb>
  );
}

/** In a narrow place it continues on the next line, so nothing is hidden. */
export function Narrow() {
  return (
    <Breadcrumb className="max-w-64" aria-label="Path to the seat map">
      <BreadcrumbItem>
        <BreadcrumbLink href="#events">Events</BreadcrumbLink>
      </BreadcrumbItem>
      <BreadcrumbItem>
        <BreadcrumbLink href="#winter-concert">Winter concert</BreadcrumbLink>
      </BreadcrumbItem>
      <BreadcrumbItem>
        <BreadcrumbLink href="#tickets">Tickets</BreadcrumbLink>
      </BreadcrumbItem>
      <BreadcrumbItem>
        <BreadcrumbPage>Seat map</BreadcrumbPage>
      </BreadcrumbItem>
    </Breadcrumb>
  );
}
