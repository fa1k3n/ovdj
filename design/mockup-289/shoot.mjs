// Renders the #289 mockup to design/ux/289-<state>.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
for (const [st, width, height] of [['chosen', 560, 480], ['own', 560, 740]]) {
  const page = await browser.newPage({ viewport: { width, height } });
  await page.goto(new URL(`index.html?s=${st}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/289-${st}.png`, here).pathname });
  console.log(`ux/289-${st}.png`);
}
await browser.close();
