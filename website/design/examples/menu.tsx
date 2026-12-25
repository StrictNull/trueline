import { Copy, Ellipsis, Mail, Pencil, Share2, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Menu,
  MenuCheckboxItem,
  MenuContent,
  type MenuContentProps,
  MenuDangerItem,
  MenuGroup,
  MenuGroupLabel,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuShortcut,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
  MenuTrigger,
} from "@/components/ui/menu";

/** Everything you can do with one thing. The dangerous item is last, on its own. */
export default function Example(props: MenuContentProps) {
  return (
    <Menu>
      <MenuTrigger render={<Button variant="secondary" iconOnly aria-label="Event actions" />}>
        <Ellipsis aria-hidden />
      </MenuTrigger>
      <MenuContent {...props}>
        <MenuItem aria-keyshortcuts="Meta+E">
          <Pencil aria-hidden />
          Edit event
          <MenuShortcut>⌘E</MenuShortcut>
        </MenuItem>
        <MenuItem aria-keyshortcuts="Meta+D">
          <Copy aria-hidden />
          Duplicate
          <MenuShortcut>⌘D</MenuShortcut>
        </MenuItem>
        <MenuSub>
          <MenuSubTrigger>
            <Share2 aria-hidden />
            Share
          </MenuSubTrigger>
          <MenuSubContent>
            <MenuItem>Copy link</MenuItem>
            <MenuItem>Copy for social media</MenuItem>
            <MenuItem>Print a poster</MenuItem>
          </MenuSubContent>
        </MenuSub>
        <MenuItem disabled>
          <Mail aria-hidden />
          Email guests
        </MenuItem>
        <MenuSeparator />
        <MenuDangerItem>
          <Trash2 aria-hidden />
          Delete event
        </MenuDangerItem>
      </MenuContent>
    </Menu>
  );
}

/** Settings of a view. Items with a tick keep the menu open, so several can be changed at once. */
export function ViewSettings() {
  const [columns, setColumns] = useState({ email: true, seat: false });
  const [sort, setSort] = useState("newest");
  return (
    <Menu>
      <MenuTrigger render={<Button variant="secondary" />}>View</MenuTrigger>
      <MenuContent>
        <MenuGroup>
          <MenuGroupLabel>Columns</MenuGroupLabel>
          <MenuCheckboxItem checked={columns.email} onCheckedChange={(email) => setColumns({ ...columns, email })}>
            Email
          </MenuCheckboxItem>
          <MenuCheckboxItem checked={columns.seat} onCheckedChange={(seat) => setColumns({ ...columns, seat })}>
            Seat
          </MenuCheckboxItem>
        </MenuGroup>
        <MenuSeparator />
        <MenuRadioGroup value={sort} onValueChange={setSort}>
          <MenuGroupLabel>Sort by</MenuGroupLabel>
          <MenuRadioItem value="newest">Newest order</MenuRadioItem>
          <MenuRadioItem value="name">Guest name</MenuRadioItem>
        </MenuRadioGroup>
      </MenuContent>
    </Menu>
  );
}
