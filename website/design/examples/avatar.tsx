import { Avatar, AvatarCount, AvatarGroup, type AvatarProps } from "@/components/ui/avatar";

/** A drawn portrait, so the example works without a network. */
const portrait = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 80"><rect width="80" height="80" fill="#cfe0d6"/><circle cx="40" cy="32" r="15" fill="#7a4b32"/><path d="M10 80c0-20 13-30 30-30s30 10 30 30" fill="#2f5d50"/></svg>',
)}`;

/** Initials come from the name. */
export default function Example(props: Partial<AvatarProps>) {
  return <Avatar name="Ada Berg" {...props} />;
}

/** Initials show until the picture has loaded, and stay when it fails. */
export function WithPicture() {
  return (
    <div className="flex items-center gap-inline-md">
      <Avatar name="Ingrid Solheim" src={portrait} size="sm" />
      <Avatar name="Ingrid Solheim" src={portrait} />
      <Avatar name="Ingrid Solheim" src={portrait} size="lg" />
      <Avatar name="Omar Haddad" src="data:image/png;base64,broken" size="lg" />
    </div>
  );
}

/** Next to a name the picture says nothing new, so it is hidden from screen readers. */
export function WithName() {
  return (
    <div className="flex items-center gap-inline-md">
      <Avatar aria-hidden name="Omar Haddad" />
      <div>
        <p className="text-label-md">Omar Haddad</p>
        <p className="text-body-sm text-muted-foreground">Sells tickets at the door</p>
      </div>
    </div>
  );
}

/** A few people, and how many more there are. */
export function Group() {
  return (
    <AvatarGroup aria-label="Crew for Winter concert">
      <Avatar name="Ada Berg" />
      <Avatar name="Ingrid Solheim" src={portrait} />
      <Avatar name="Omar Haddad" />
      <AvatarCount count={12} label="12 more people" />
    </AvatarGroup>
  );
}
