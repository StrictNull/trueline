import { Button } from "@/components/ui/button";

export function Orders({ total }: { total: number }) {
  return (
    <main className="mx-auto flex max-w-content flex-col gap-stack-md p-gutter">
      <h1 className="text-title-md">Orders</h1>
      <p className="text-body-sm text-muted-foreground">{total} this week</p>
      <Button variant="secondary">Export orders</Button>
    </main>
  );
}
