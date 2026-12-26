// Renders the #453 mockup to design/ux/453-card-<state>.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
for (const st of ['match', 'plays', 'next', 'else', 'many', 'card', 'person', 'deck', 'light', 'sv']) {
  const page = await browser.newPage({ viewport: { width: 1366, height: 768 } });
  page.on('pageerror', e => console.log(st, e.message));
  await page.goto(new URL(`index.html?s=${st}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/453-card-${st}.png`, here).pathname });
}
await browser.close();
