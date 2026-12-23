// Renders the #232 mockup to design/ux/232-<state>.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
for (const [st, width, height] of [['saved', 900, 930], ['days', 900, 930], ['private', 900, 880]]) {
  const page = await browser.newPage({ viewport: { width, height } });
  await page.goto(new URL(`index.html?s=${st}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/232-${st}.png`, here).pathname });
  console.log(`ux/232-${st}.png`);
}
await browser.close();
