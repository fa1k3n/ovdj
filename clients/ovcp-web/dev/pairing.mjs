// A headless check of pairing (#5) against the fake server in --pair mode, with screenshots:
//   node dev/pairing.mjs [OUT_DIR]
// Needs a browser: see dev/browser.mjs.
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { launch } from './browser.mjs';

const OUT = process.argv[2] || '/tmp';
const PORT = 18000 + Math.floor(Math.random() * 1000);
const dev = path.dirname(fileURLToPath(import.meta.url));

const fake = spawn(process.execPath, [path.join(dev, 'fake.mjs'), '--port', String(PORT), '--pair'], { stdio: ['ignore', 'pipe', 'inherit'] });
await new Promise(r => fake.stdout.once('data', r));
const browser = await launch();
let failed = false;
const check = (c, m) => { console.log(c ? 'ok  ' : 'FAIL', m); if (!c) failed = true; };
try {
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 } })).newPage();
  await page.goto(`http://127.0.0.1:${PORT}/`);
  await page.waitForSelector('#pairview:not([hidden])', { timeout: 5000 });
  check(await page.isVisible('#pin'), 'a screen not paired shows "Pair this device"');
  await page.screenshot({ path: `${OUT}/ovcp-web-pair.png` });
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
  await page.screenshot({ path: `${OUT}/ovcp-web-pair-wrong.png` });

  await page.fill('#pin', '123456');
  await page.click('#pairgo');
  await page.waitForSelector('#pairview', { state: 'hidden', timeout: 5000 });
  await page.waitForFunction(() => document.getElementById('conn').textContent.includes('Connected'));
  check(true, 'the right PIN: the in-game screen');

  await page.reload();
  await page.waitForFunction(() => document.getElementById('conn').textContent.includes('Connected'));
  check(await page.isHidden('#pairview'), 'still paired after a reload');

  // a second tab (#881): one of them has the connection, and the other says so and lets it be
  const hellos = async () => (await (await fetch(`http://127.0.0.1:${PORT}/fake/log`)).json()).received.filter(r => r.cmd.startsWith('HELLO')).length;
  const up = p => p.waitForFunction(() => document.getElementById('conn').textContent.includes('Connected'), null, { timeout: 6000 });
  const waits = p => p.waitForSelector('#elsewhere:not([hidden])', { timeout: 6000 });
  const n0 = await hellos(), second = await page.context().newPage();
  await second.goto(`http://127.0.0.1:${PORT}/`);
  await up(second); await waits(page);
  await page.waitForTimeout(6000);
  check(await hellos() === n0 + 1, 'two tabs of a paired browser: the one opened last is connected, and stays so');
  check(await page.isHidden('#down') && await page.isHidden('#away') && await second.isHidden('#elsewhere'), 'the other says where it is open, and not that Engine is gone');
  await page.screenshot({ path: `${OUT}/ovcp-web-elsewhere.png` });
  await page.click('#usehere');
  await up(page); await waits(second);
  await page.waitForTimeout(3000);
  check(await hellos() === n0 + 2 && await page.isHidden('#elsewhere'), '"Use it here" takes it back, once');
  await second.click('#usehere');
  await up(second); await waits(page);
  await second.close({ runBeforeUnload: false });
  await up(page);
  check(await page.isHidden('#elsewhere'), 'the tab that has it is closed: the other goes on by itself');

  await page.click('#menubtn');
  await page.click('#pairother');
  await page.waitForFunction(() => /\d{6}/.test(document.getElementById('letpin').textContent));
  check(true, 'the corner menu shows the PIN for another device');
  await page.screenshot({ path: `${OUT}/ovcp-web-pair-menu.png` });

  await page.click('#letx');
  await page.click('#menubtn');
  await page.click('#forget');
  await page.click('#devyes');
  await page.waitForSelector('#pairview:not([hidden])', { timeout: 5000 });
  check(await page.evaluate(() => localStorage.getItem('rinkdj.pairing')) === null, '"Forget this device": pair again');
} finally {
  await browser.close();
  fake.kill();
}
console.log(`screenshots in ${OUT}`);
process.exit(failed ? 1 : 0);
