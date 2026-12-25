import { CreditCard, Ticket, Users } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Tabs, TabsList, TabsPanel, TabsTab, type TabsProps } from "@/components/ui/tabs";

/** Views of the same event, one at a time. */
export default function Example(props: TabsProps) {
  return (
    <Tabs defaultValue="orders" {...props}>
      <TabsList aria-label="Winter concert">
        <TabsTab value="orders">Orders</TabsTab>
        <TabsTab value="guests">Guests</TabsTab>
        <TabsTab value="messages">Messages</TabsTab>
        <TabsTab value="payouts" disabled>
          Payouts
        </TabsTab>
      </TabsList>
      <TabsPanel value="orders">186 orders, and 4 of them are waiting for payment.</TabsPanel>
      <TabsPanel value="guests">318 guests have a ticket.</TabsPanel>
      <TabsPanel value="messages">You have not sent any messages.</TabsPanel>
      <TabsPanel value="payouts">The first payout is on Monday.</TabsPanel>
    </Tabs>
  );
}

/** With icons and a count. */
export function WithIcons() {
  return (
    <Tabs defaultValue="tickets">
      <TabsList aria-label="Sales">
        <TabsTab value="tickets">
          <Ticket aria-hidden />
          Tickets
        </TabsTab>
        <TabsTab value="guests">
          <Users aria-hidden />
          Guests
          <Badge>318</Badge>
        </TabsTab>
        <TabsTab value="payments">
          <CreditCard aria-hidden />
          Payments
        </TabsTab>
      </TabsList>
      <TabsPanel value="tickets">Standard, member and child tickets.</TabsPanel>
      <TabsPanel value="guests">Everyone who has a ticket.</TabsPanel>
      <TabsPanel value="payments">Card and invoice.</TabsPanel>
    </Tabs>
  );
}

/** On the side, for settings with many sections. The up and down arrows move between the tabs. */
export function Vertical() {
  return (
    <Tabs defaultValue="details" orientation="vertical">
      <TabsList aria-label="Event settings">
        <TabsTab value="details">Details</TabsTab>
        <TabsTab value="tickets">Tickets</TabsTab>
        <TabsTab value="receipt">Receipt</TabsTab>
      </TabsList>
      <TabsPanel value="details">Name, place and time.</TabsPanel>
      <TabsPanel value="tickets">Ticket types and prices.</TabsPanel>
      <TabsPanel value="receipt">What guests get by email.</TabsPanel>
    </Tabs>
  );
}

/** When the tabs do not fit, they scroll sideways. */
export function ManyTabs() {
  const months = ["January", "February", "March", "April", "May", "June"];
  return (
    <Tabs defaultValue="January" className="max-w-80">
      <TabsList aria-label="Month">
        {months.map((month) => (
          <TabsTab key={month} value={month}>
            {month}
          </TabsTab>
        ))}
      </TabsList>
      {months.map((month) => (
        <TabsPanel key={month} value={month}>
          Events in {month}.
        </TabsPanel>
      ))}
    </Tabs>
  );
}
