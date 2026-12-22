// Renders the #181 mockup to design/ux/181-<state>.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
for (const [st, width, height] of [['sheet', 1010, 940], ['a', 1366, 768], ['b', 1366, 768], ['c', 1366, 768]]) {
  const page = await browser.newPage({ viewport: { width, height } });
  await page.goto(new URL(`index.html?s=${st}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/181-${st}.png`, here).pathname });
  console.log(`ux/181-${st}.png`);
}
await browser.close();
