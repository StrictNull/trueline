import { CalendarDays, ChartColumn, Settings, Ticket, Users } from "lucide-react";
import type { ReactNode } from "react";
import { Avatar } from "@/components/ui/avatar";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarHeader,
  SidebarLink,
  SidebarProvider,
  type SidebarProviderProps,
  SidebarText,
  SidebarTrigger,
} from "@/components/ui/sidebar";

function Page({ children }: { children?: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <header className="flex items-center gap-inline-sm border-border border-b-thin p-2">
        <SidebarTrigger />
        <p className="text-heading-sm">Orders</p>
      </header>
      <p className="p-gutter text-body-sm text-muted-foreground">{children}</p>
    </div>
  );
}

/** The menu of an app. The button in the page header folds it to icons, or opens it as a sheet on a small screen. */
export default function Example(props: SidebarProviderProps) {
  return (
    <SidebarProvider className="h-120 min-h-0 overflow-hidden rounded-card border border-thin border-border" {...props}>
      <Sidebar className="h-full">
        <SidebarHeader>
          <span className="grid size-control-md shrink-0 place-items-center rounded-control bg-sidebar-primary text-sidebar-primary-foreground">
            <Ticket aria-hidden className="size-icon-md" />
          </span>
          <SidebarText>Harbour Events</SidebarText>
        </SidebarHeader>
        <SidebarContent>
          <SidebarGroup>
            <SidebarLink href="#events" icon={<CalendarDays aria-hidden />} label="Events" />
            <SidebarLink href="#orders" icon={<Ticket aria-hidden />} label="Orders" badge={4} current />
            <SidebarLink href="#guests" icon={<Users aria-hidden />} label="Guests" />
          </SidebarGroup>
          <SidebarGroup label="Organisation">
            <SidebarLink href="#reports" icon={<ChartColumn aria-hidden />} label="Reports" />
            <SidebarLink href="#settings" icon={<Settings aria-hidden />} label="Settings" />
          </SidebarGroup>
        </SidebarContent>
        <SidebarFooter>
          <Avatar aria-hidden name="Ada Berg" />
          <SidebarText>Ada Berg</SidebarText>
        </SidebarFooter>
      </Sidebar>
      <Page>4 orders are waiting for payment.</Page>
    </SidebarProvider>
  );
}

/** Starts folded, for work that needs the space. Point at an icon, or move to it with Tab, to see its name. */
export function Folded() {
  return (
    <SidebarProvider defaultCollapsed className="h-72 min-h-0 overflow-hidden rounded-card border border-thin border-border">
      <Sidebar className="h-full" label="Seat map menu">
        <SidebarContent className="pt-2">
          <SidebarGroup>
            <SidebarLink href="#events-folded" icon={<CalendarDays aria-hidden />} label="Events" />
            <SidebarLink href="#orders-folded" icon={<Ticket aria-hidden />} label="Orders" badge={4} current />
          </SidebarGroup>
          <SidebarGroup label="Organisation">
            <SidebarLink href="#reports-folded" icon={<ChartColumn aria-hidden />} label="Reports" />
          </SidebarGroup>
        </SidebarContent>
      </Sidebar>
      <Page>The page gets the rest of the width.</Page>
    </SidebarProvider>
  );
}
