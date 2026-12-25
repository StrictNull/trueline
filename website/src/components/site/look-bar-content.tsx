import { Button, ButtonLink } from "@/components/ui/button";
import { type Look, wear } from "@/lib/look";

export default function LookBarContent({ look }: { look: Look }) {
  return (
    <div className="pointer-events-auto flex flex-wrap items-center gap-x-gutter gap-y-2 rounded-card border border-thin border-border bg-popover px-inset-card py-inset-cell text-popover-foreground shadow-overlay">
      <p className="text-label-md">This website now uses {look.title}.</p>
      <div className="flex gap-2">
        <ButtonLink size="sm" variant="secondary" href={`/editor?r=${look.code}`}>
          Open in the editor
        </ButtonLink>
        <Button size="sm" onClick={() => wear(undefined)}>
          Put it back
        </Button>
      </div>
    </div>
  );
}
