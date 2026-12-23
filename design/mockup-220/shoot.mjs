// Renders the #220 mockup to design/ux/220-<state>.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
const page = await browser.newPage({ viewport: { width: 1366, height: 768 } });
for (const st of ['ingame', 'gametype', 'deck']) {
  await page.goto(new URL(`index.html?state=${st}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/220-${st}.png`, here).pathname });
}
await browser.close();
