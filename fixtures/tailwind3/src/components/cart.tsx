import { Trash } from "lucide-react";
import { Button } from "./ui/button";

export function Cart({ items }: { items: { id: string; name: string }[] }) {
  return (
    <ul className="max-w-page rounded-lg bg-background font-code dark:bg-muted">
      {items.map((item) => (
        <li key={item.id} className="w-[37px] text-emerald-600">
          {item.name}
          <Button>
            <Trash />
          </Button>
        </li>
      ))}
    </ul>
  );
}
