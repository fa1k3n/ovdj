// The headless Chromium of the browser tests (ui.mjs, app.mjs, pairing.mjs), found in one place.
//
// PLAYWRIGHT is the path of playwright-core's index.mjs and CHROMIUM the browser. Without them: the playwright-core
// in npx's cache and the browser it installed, which this gives:
//   npx playwright-core@1.64.1 install --only-shell chromium
import fs from 'node:fs';
import path from 'node:path';

const HOME = process.env.HOME;
const under = (dir, rest) => (fs.existsSync(dir) ? fs.readdirSync(dir) : []).map(x => path.join(dir, x, rest)).find(f => fs.existsSync(f));
const playwright = process.env.PLAYWRIGHT || under(`${HOME}/.npm/_npx`, 'node_modules/playwright-core/index.mjs');
const executablePath = process.env.CHROMIUM || under(`${HOME}/.cache/ms-playwright`, 'chrome-headless-shell-linux64/chrome-headless-shell');
if (!playwright || !executablePath) {
  console.error('No browser for the tests: npx playwright-core@1.64.1 install --only-shell chromium');
  process.exit(2);
}
const { chromium } = await import(playwright);
export const launch = () => chromium.launch({ executablePath });
