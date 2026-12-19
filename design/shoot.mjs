// Renders design/mockup.html to design/ux/<view>-<theme>.png for every view and skin.
// Usage: node design/shoot.mjs [path to playwright-core]
// Without a path it imports playwright-core as installed (npm i playwright-core). CHROME may name a Chromium binary to use.
import { mkdirSync } from "node:fs";
const pw = process.argv[2] ?? "playwright-core";
const { chromium } = await import(pw);
const here = new URL(".", import.meta.url);
mkdirSync(new URL("ux/", here), { recursive: true });
const browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : {});
const desktop = await browser.newPage({ viewport: { width: 1280, height: 800 } });
const phone = await browser.newPage({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2 });
for (const view of ["game", "plan", "tracks", "deck", "phone"]) for (const theme of ["lcars", "solarized-dark", "solarized-light"]) {
  const page = view === "phone" ? phone : desktop;
  await page.goto(new URL(`mockup.html?view=${view}&theme=${theme}`, here).href);
  await page.waitForTimeout(200);
  await page.screenshot({ path: new URL(`ux/${view}-${theme}.png`, here).pathname });
  console.log(`ux/${view}-${theme}.png`);
}
// the cover-art setting off, for comparison
await desktop.goto(new URL("mockup.html?view=game&theme=solarized-dark&covers=0", here).href);
await desktop.waitForTimeout(200);
await desktop.screenshot({ path: new URL("ux/game-solarized-dark-nocovers.png", here).pathname });
await browser.close();
