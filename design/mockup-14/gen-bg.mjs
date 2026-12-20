// Renders gen-bg.html to bg-arena.jpg (1920x1080). node gen-bg.mjs
const { chromium } = await import(`${process.env.HOME}/.cache/mytrip-shots/node_modules/playwright-core/index.mjs`);
import { pathToFileURL } from 'node:url';
import path from 'node:path';
const dir = path.dirname(new URL(import.meta.url).pathname);
const b = await chromium.launch({ executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium_headless_shell-1243/chrome-headless-shell-linux64/chrome-headless-shell` });
const p = await b.newPage({ viewport: { width: 1920, height: 1080 } });
await p.goto(pathToFileURL(path.join(dir, 'gen-bg.html')).href);
await p.waitForTimeout(300);
await p.screenshot({ path: path.join(dir, 'bg-arena.jpg'), type: 'jpeg', quality: 82 });
await b.close();
