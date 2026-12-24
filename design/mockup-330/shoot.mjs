// Renders the #330 mockup to design/ux/330-<state>.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
for (const st of ['covers', 'covers-open', 'timeline-proposal', 'timeline', 'timeline-gap', 'timeline-open', 'ingame']) {
  const page = await browser.newPage({ viewport: { width: 1366, height: 768 } });
  await page.goto(new URL(`index.html?s=${st}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/330-${st}.png`, here).pathname });
  console.log(`ux/330-${st}.png`);
}
await browser.close();
