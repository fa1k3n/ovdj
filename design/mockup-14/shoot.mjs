// Renders the #14 mockups to design/ux/14-*.png: node design/mockup-14/shoot.mjs [outdir]
// Needs playwright-core and a Chromium headless shell; adjust the paths below to your machine.
const { chromium } = await import(`${process.env.HOME}/.cache/mytrip-shots/node_modules/playwright-core/index.mjs`);
import { pathToFileURL } from 'node:url';
import path from 'node:path';
const dir = path.dirname(new URL(import.meta.url).pathname);
const out = process.argv[2] || path.join(dir, '../ux');
const shots = [
  ['14-1-dock-collapsed', 'dock=collapsed'],
  ['14-2-dock-events', 'dock=open&tab=events'],
  ['14-2-dock-events-1366x768', 'dock=open&tab=events', 1366, 768],
  ['14-3-dock-max-home', 'dock=max&tab=home'],
  ['14-4a-away-lineup-missing', 'dock=open&tab=away&pre=1'],
  ['14-4b-officials-not-published', 'dock=open&tab=officials&pre=1'],
  ['14-5-undo-ring', 'dock=open&tab=events&undo=1'],
  ['14-6-settings-ovr', 'view=settings'],
  ['14-7-ovr-off', 'ovr=0'],
  ['14-8-dock-events-1920x1080', 'dock=open&tab=events', 1920, 1080],
  ['14-9-solarized-light-background', '', 1000, 560, 'solarized.html'],
];
const browser = await chromium.launch({ executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium_headless_shell-1243/chrome-headless-shell-linux64/chrome-headless-shell` });
for (const [name, qs, w = 1456, h = 816, file = 'mockup.html'] of shots) {
  const page = await browser.newPage({ viewport: { width: w, height: h } });
  page.on('pageerror', e => console.log('ERR', name, e.message));
  await page.goto(pathToFileURL(path.join(dir, file)).href + '?' + qs);
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(150);
  await page.screenshot({ path: path.join(out, name + '.png') });
  await page.close();
  console.log(name);
}
await browser.close();
