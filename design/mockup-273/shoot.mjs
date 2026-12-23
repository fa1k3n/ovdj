// Renders the #273 mockup to design/ux/273-<state>.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
for (const [st, width, height] of [['set', 900, 1400], ['learn', 900, 1400]]) {
  const page = await browser.newPage({ viewport: { width, height } });
  await page.goto(new URL(`index.html?s=${st}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/273-${st}.png`, here).pathname });
  console.log(`ux/273-${st}.png`);
}
await browser.close();
