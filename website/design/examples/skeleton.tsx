import { Skeleton, type SkeletonProps } from "@/components/ui/skeleton";

/** Takes the place of something that is on its way, in the same size. */
export default function Example(props: SkeletonProps) {
  return <Skeleton className="size-24" {...props} />;
}

/** Text lines are as high as the text style around them, so nothing moves when the guests arrive. */
export function GuestList() {
  return (
    <div role="status" className="flex max-w-form flex-col gap-stack-md">
      <span className="sr-only">Loading guests</span>
      {["w-32", "w-40", "w-24"].map((width) => (
        <div key={width} className="flex items-center gap-inline-md">
          <Skeleton shape="circle" className="size-control-md" />
          <div className="flex-1">
            <div className="text-label-md">
              <Skeleton shape="text" className={width} />
            </div>
            <div className="text-body-sm">
              <Skeleton shape="text" className="w-48 max-w-full" />
            </div>
          </div>
        </div>
      ))}
    </div>
  );
}

/** A card with a picture. */
export function EventCard() {
  return (
    <div role="status" className="flex max-w-80 flex-col gap-stack-md">
      <span className="sr-only">Loading event</span>
      <Skeleton className="aspect-video w-full" />
      <div className="text-heading-md">
        <Skeleton shape="text" className="w-3/4" />
      </div>
    </div>
  );
}
