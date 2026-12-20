// A headless check of pairing (#5) against the fake server in --pair mode, with screenshots:
//   node dev/pairing.mjs [OUT_DIR]
// PLAYWRIGHT (the playwright-core index.mjs) and CHROME (a Chromium headless shell) say where they are; the
// defaults are the owner's laptop.
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HOME = process.env.HOME;
const { chromium } = await import(process.env.PLAYWRIGHT || `${HOME}/.cache/mytrip-shots/node_modules/playwright-core/index.mjs`);
const CHROME = process.env.CHROME || `${HOME}/.cache/ms-playwright/chromium_headless_shell-1243/chrome-headless-shell-linux64/chrome-headless-shell`;
const OUT = process.argv[2] || '/tmp';
const PORT = 18000 + Math.floor(Math.random() * 1000);
const dev = path.dirname(fileURLToPath(import.meta.url));

const fake = spawn(process.execPath, [path.join(dev, 'fake.mjs'), '--port', String(PORT), '--pair'], { stdio: ['ignore', 'pipe', 'inherit'] });
await new Promise(r => fake.stdout.once('data', r));
const browser = await chromium.launch({ executablePath: CHROME });
let failed = false;
const check = (c, m) => { console.log(c ? 'ok  ' : 'FAIL', m); if (!c) failed = true; };
try {
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 } })).newPage();
  await page.goto(`http://127.0.0.1:${PORT}/`);
  await page.waitForSelector('#pairview:not([hidden])', { timeout: 5000 });
  check(await page.isVisible('#pin'), 'a screen not paired shows "Pair this screen"');
  await page.screenshot({ path: `${OUT}/rcp-web-pair.png` });
  // The heartbeat goes on while the screen waits for its PIN: PING is allowed before pairing, so no reconnects.
  await page.waitForTimeout(6500);
  const log = await (await fetch(`http://127.0.0.1:${PORT}/fake/log`)).json();
  check(log.received.filter(r => r.cmd.startsWith('HELLO')).length === 1 && log.received.some(r => r.cmd === 'PING'), 'the pairing view keeps its connection with PING (no reconnects)');
  check(await page.isHidden('#down'), 'no "Offline" banner over the pairing view');

  await page.fill('#pin', '000000');
  await page.fill('#pairname', 'Bench tablet');
  await page.click('#pairgo');
  await page.waitForFunction(() => document.getElementById('pairerr').textContent !== '');
  check((await page.textContent('#pairerr')).startsWith('Wrong PIN'), 'a wrong PIN is refused');
  await page.screenshot({ path: `${OUT}/rcp-web-pair-wrong.png` });

  await page.fill('#pin', '123456');
  await page.click('#pairgo');
  await page.waitForSelector('#pairview', { state: 'hidden', timeout: 5000 });
  await page.waitForFunction(() => document.getElementById('conn').textContent.includes('Connected'));
  check(true, 'the right PIN: the in-game screen');

  await page.reload();
  await page.waitForFunction(() => document.getElementById('conn').textContent.includes('Connected'));
  check(await page.isHidden('#pairview'), 'still paired after a reload');

  await page.click('#menubtn');
  await page.click('#pairother');
  await page.waitForFunction(() => /\d{6}/.test(document.getElementById('pinout').textContent));
  check(true, 'the corner menu shows the PIN for another screen');
  await page.screenshot({ path: `${OUT}/rcp-web-pair-menu.png` });

  await page.click('#forget');
  await page.waitForSelector('#pairview:not([hidden])', { timeout: 5000 });
  check(await page.evaluate(() => localStorage.getItem('rinkdj.pairing')) === null, '"Forget this screen": pair again');
} finally {
  await browser.close();
  fake.kill();
}
console.log(`screenshots in ${OUT}`);
process.exit(failed ? 1 : 0);
