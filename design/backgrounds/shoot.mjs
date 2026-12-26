// Renders In-game's backgrounds (#441) to clients/ovcp-web/bg/<sport>.jpg. PLAYWRIGHT: playwright-core's index.mjs; CHROMIUM: the browser.
import { mkdirSync } from 'node:fs';
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const here = new URL('.', import.meta.url), to = new URL('../../clients/ovcp-web/bg/', here);
mkdirSync(to, { recursive: true });
const browser = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
page.on('pageerror', e => { console.error(e.message); process.exitCode = 1; });
for (const sport of ['hockey', 'bandy', 'skating', 'wrestling', 'handball', 'basketball', 'hall']) {
  await page.goto(new URL(`index.html?sport=${sport}`, here).href);
  await page.screenshot({ path: new URL(`${sport}.jpg`, to).pathname, type: 'jpeg', quality: 82 });
}
await browser.close();
