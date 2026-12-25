import { useMatches } from "@tanstack/react-router";
import { SITE } from "@/lib/site";

/** The address of the page, and what a link to it looks like in a chat. Follows the title and description of the route. */
export function SocialTags() {
  const matches = useMatches();
  const meta = matches.flatMap((match) => match.meta ?? []);
  const title = meta.findLast((tag) => tag?.title)?.title;
  const description = meta.findLast((tag) => tag?.name === "description")?.content;
  const url = SITE + (matches.at(-1)?.pathname.replace(/(.)\/$/, "$1") ?? "/");
  return (
    <>
      <link rel="canonical" href={url} />
      <meta property="og:site_name" content="Trueline" />
      <meta property="og:type" content="website" />
      <meta property="og:url" content={url} />
      <meta property="og:title" content={title} />
      <meta property="og:description" content={description} />
      <meta property="og:image" content={`${SITE}/social.png`} />
      <meta property="og:image:width" content="1200" />
      <meta property="og:image:height" content="630" />
      <meta property="og:image:alt" content="Hold every screen to the same line. Trueline" />
      <meta name="twitter:card" content="summary_large_image" />
    </>
  );
}
