// Renders the #123 mockup to design/ux/123-arrange.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
const page = await browser.newPage({ viewport: { width: 1366, height: 768 } });
{
  await page.goto(new URL(`index.html`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/123-arrange.png`, here).pathname });
}
await browser.close();
