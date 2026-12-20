// Renders the #60 mockup to design/ux/60-standby-<state>.png. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url);
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
const page = await browser.newPage({ viewport: { width: 1366, height: 768 } });
for (const st of ['lost', 'standby', 'back', 'nostandby', 'setup']) {
  await page.goto(new URL(`index.html?state=${st}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/60-standby-${st}.png`, here).pathname });
  console.log(`ux/60-standby-${st}.png`);
}
await browser.close();
