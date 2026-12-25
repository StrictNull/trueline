// Serves the pages of this folder, and opens them in a real browser.
import { after, before } from "node:test";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { createServer } from "vite";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));

/** `it.page` is there when the tests of the file start. */
export function open(file, ready) {
  const it = {};
  let server;
  let browser;
  before(async () => {
    const cacheDir = here(`../node_modules/.vite-test/${file}`);
    server = await createServer({ configFile: here("../vite.config.ts"), root: here("."), cacheDir, logLevel: "error", server: { port: 0 } });
    await server.listen();
    browser = await chromium.launch();
    it.page = await browser.newPage();
    it.page.setDefaultTimeout(5000);
    await it.page.goto(server.resolvedUrls.local[0] + file);
    await it.page.waitForSelector(ready, { timeout: 30_000 });
  });
  after(async () => {
    await browser?.close();
    await server?.close();
  });
  return it;
}
