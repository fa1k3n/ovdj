// Renders the #109 mockup to design/ux/109-meter-<state>.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
const page = await browser.newPage({ viewport: { width: 1366, height: 768 } });
for (const st of ['file', 'loud', 'quiet', 'spotify', 'zoom']) {
  await page.goto(new URL(st === 'zoom' ? 'index.html?zoom' : `index.html?state=${st}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/109-meter-${st}.png`, here).pathname });
  console.log(`ux/109-meter-${st}.png`);
}
await browser.close();
