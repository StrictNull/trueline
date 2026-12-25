// What designers agree on: few fonts, letters and lines that are easy to read, one main button, headings in order.
// WCAG asks for none of it, so it only warns. The website says where each rule comes from.

export async function design(stage, report) {
  const { read, fonts, thin, long, color, together, headings, over } = await stage.call("design");
  const add = async (rule, el, message, more) =>
    report.add({ rule, level: "warn", at: el === undefined ? undefined : await stage.call("describe", el), message, by: "person", mode: stage.current, ...more });

  report.count("font-count");
  const own = fonts.filter((f) => !f.excused);
  const counted = own.length > 2 ? own : fonts;
  if (counted.length > 2) {
    const third = own.length > 2 ? own[2] : fonts.find((f) => f.excused);
    const names = counted.map((f) => f.font).join(", ");
    await add("font-count", third.el, `This page has ${counted.length} fonts, without the one for code: ${names}. Use one for headings and one for text, or one for both.`, { what: third.font });
  }

  report.count("thin-text", read);
  for (const { el, weight, size } of thin) {
    await add("thin-text", el, `Letters with weight ${weight} at ${size} px are hard to read for many people. Use weight 400 or more.`, { score: weight });
  }

  report.count("line-length", long.length);
  for (const { el, letters, most, length, size } of long) {
    const aim = most === 40 ? "at most 40" : "45 to 75";
    if (letters > most) await add("line-length", el, `Lines of about ${letters} characters are tiring to read. Make the text narrower, with ${aim} on a line.`, { score: -letters });
    if (length >= 200 && size < 16) await add("body-size", el, `A text of ${length} characters at ${size} px. Use at least 16 px for text that people read, not only look at.`, { score: size });
  }

  if (color) {
    report.count("main-action");
    for (const { el, first, second } of together) {
      await add("main-action", el, `"${first}" and "${second}" are both main buttons, close to each other. Keep that look for the one thing people should do here.`);
    }
  } else report.skip("main-action", "The stylesheet has no colour called `primary`, so nobody can tell which buttons are the main ones.");

  report.count("heading-order", headings.length);
  const top = headings.filter((h) => h.level === 1);
  // Behind a dialog the page can be hidden, and then its title is too.
  if (!top.length && !over) await add("heading-order", undefined, "This page has no `h1`. Screen readers use it to go to where the content starts.", { what: "no h1" });
  if (top.length > 1) await add("heading-order", top[1].el, `This page has ${top.length} headings with level 1. Keep it for the title of the page.`, { what: "second h1" });
  for (const [i, { el, level }] of headings.entries()) {
    const before = headings[i - 1]?.level;
    if (before && level > before + 1) await add("heading-order", el, `Goes from level ${before} to level ${level}. Use level ${before + 1}, and a text style for the size.`, { what: `h${before} to h${level}` });
  }
}
