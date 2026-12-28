// Renders the #467 mockup to design/ux/467-<state>.png.
import { launch } from '../../clients/ovcp-web/dev/browser.mjs';
const here = new URL('.', import.meta.url);
const browser = await launch();
for (const [name, q, width] of [['1-hockey', 's=off', 760], ['2-handball', 's=hand', 760], ['3-basketball-light', 's=basket&light', 760], ['4-sheet', 's=sheet', 1040]]) {
  const page = await browser.newPage({ viewport: { width, height: 300 } });
  await page.goto(new URL(`index.html?${q}`, here).href);
  await page.waitForTimeout(300);
  await page.screenshot({ path: new URL(`../ux/467-${name}.png`, here).pathname, fullPage: true });
}
await browser.close();
