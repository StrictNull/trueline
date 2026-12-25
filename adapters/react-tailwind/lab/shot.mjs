// node lab/shot.mjs button,input [port] [folder]
// Takes a picture in five modes and runs axe on each. Needs `bun run dev` on that port.
import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { chromium } from "playwright";

const [names = "button", port = "5180", folder = "shots.local"] = process.argv.slice(2);
mkdirSync(folder, { recursive: true });
const axe = createRequire(import.meta.url).resolve("axe-core");
const browser = await chromium.launch();
const modes = { light: "", dark: "&theme=dark", compact: "&density=compact", rtl: "&dir=rtl", contrast: "&contrast=more" };
let failures = 0;
await Promise.all(
  Object.entries(modes).map(async ([mode, query]) => {
    const page = await browser.newPage({ viewport: { width: 900, height: 700 } });
    page.on("pageerror", (e) => console.log(`${mode}: page error: ${e.message}`));
    page.on("console", (m) => ["error", "warning"].includes(m.type()) && console.log(`${mode}: ${m.type()}: ${m.text().slice(0, 300)}`));
    await page.goto(`http://localhost:${port}/?component=${names}${query}`);
    await page.waitForSelector("[data-component]");
    await page.evaluate(() => document.fonts.ready);
    await page.addScriptTag({ path: axe });
    const { violations } = await page.evaluate(() =>
      window.axe.run(document, { runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"], rules: { "page-has-heading-one": { enabled: false }, "heading-order": { enabled: false } } }),
    );
    for (const v of violations) for (const n of v.nodes) failures++, console.log(`${mode}: ${v.id}: ${n.target.join(" ")}: ${n.failureSummary?.split("\n")[1]?.trim()}`);
    await page.screenshot({ path: `${folder}/${names.replaceAll(",", "-")}-${mode}.png`, fullPage: true });
    await page.close();
  }),
);
await browser.close();
console.log(failures ? `${failures} axe failures` : "axe: nothing found in 5 modes");
process.exit(failures ? 1 : 0);
