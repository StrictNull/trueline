import guest from "./samples/guest.txt?raw";
import newsletter from "./samples/newsletter.txt?raw";
import plan from "./samples/plan.txt?raw";

/** What agents often write when nothing holds them back. Text files, because they are wrong on purpose. */
export const SAMPLES = [
  { name: "A pricing card", file: "plan.tsx", source: plan.trimEnd() },
  { name: "A guest in a list", file: "guest.tsx", source: guest.trimEnd() },
  { name: "A sign-up form", file: "newsletter.tsx", source: newsletter.trimEnd() },
];
