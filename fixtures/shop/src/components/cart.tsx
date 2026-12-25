import { Trash } from "lucide-react";

export function Cart({ items }: { items: { id: string; name: string }[] }) {
  return (
    <ul className="w-[37px] bg-background text-foreground">
      {items.map((item) => (
        <li key={item.id} className="text-emerald-600">
          {item.name}
          <button type="button">
            <Trash />
          </button>
        </li>
      ))}
    </ul>
  );
}
