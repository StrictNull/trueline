// Draws the picture that a link to the site shows in a chat: `bun build/social.ts`
import { readFileSync } from "node:fs";
import { chromium } from "playwright";

const at = (path: string) => new URL(`../${path}`, import.meta.url);
const font = readFileSync(at("node_modules/@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2"), "base64");
const mark = readFileSync(at("public/favicon.svg"), "utf8").match(/ d="([^"]+)"/)![1];

const css = readFileSync(at("src/styles/trueline.css"), "utf8");
const color = (name: string) => css.match(new RegExp(`:root \\{[^}]*?--${name}: ([^;]+);`))![1];

// Where the string crosses the top and the bottom edge.
const [top, bottom] = [732, 772];

/** One headline. On the right side of the line some letters have slipped: height, turn, weight and width of the typeface. */
const headline = (letters: string) => `<h1>Hold every<br>screen to <span class="slipped">${letters}</span><br>same line.</h1>`;
const slipped = ([
  ["t", 5, -4, 850, 80],
  ["h", -6, 5, 520, 100],
  ["e", 9, -7, 400, 125],
] as const).map(([letter, lift, turn, weight, width]) =>
  `<i style="transform:translateY(${lift}px) rotate(${turn}deg);font-variation-settings:'wght' ${weight},'wdth' ${width}">${letter}</i>`,
);

const html = `<!doctype html><style>
@font-face { font-family: Archivo; font-weight: 100 900; font-stretch: 62% 125%; src: url(data:font/woff2;base64,${font}) }
* { box-sizing: border-box; margin: 0 }
body { width: 1200px; height: 630px; overflow: hidden; position: relative; background: ${color("muted")}; color: ${color("foreground")}; font-family: Archivo }
.side { position: absolute; inset: 0; padding: 62px 64px }
.true { background: ${color("primary")}; color: ${color("primary-foreground")}; clip-path: polygon(0 0, ${top}px 0, ${bottom}px 100%, 0 100%) }
h1 { font: 700 122px/1 Archivo; font-stretch: 125%; letter-spacing: -0.03em; white-space: nowrap }
i { display: inline-block; font-style: normal; margin-inline-start: 10px }
p { position: absolute; left: 64px; bottom: 56px; display: flex; align-items: center; gap: 16px; font: 600 34px/1 Archivo; font-stretch: 125% }
p svg { width: 44px }
.line { position: absolute; inset: 0 }
</style>
<div class="side">${headline(slipped.join(""))}</div>
<div class="side true">${headline("the")}<p><svg viewBox="4 4 24 24" fill="currentColor"><path d="${mark}"/></svg>Trueline</p></div>
<svg class="line" viewBox="0 0 1200 630">
  <path d="M${top} 0L${bottom} 630" stroke="currentColor" stroke-width="3"/>
  <path transform="translate(${bottom - 6} 486) rotate(-2.7) scale(5) translate(-16 -4)" d="${mark}" fill="currentColor" stroke="#fff" stroke-width=".6"/>
</svg>`;

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
await page.setContent(html);
await page.evaluate(() => document.fonts.ready);
await page.screenshot({ path: at("public/social.png").pathname });
await browser.close();
