// The English texts of the web screen (#259): what lang/web.*.json must have. `node words.mjs sv` prints what is not translated.
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
const file = f => fs.readFileSync(new URL('../' + f, import.meta.url), 'utf8');

/** Every text in a tr('…') of app.js, both of a `tr(a ? '…' : '…')`. */
function ofCode(js) {
  const out = [];
  for (const m of js.matchAll(/\btr\(/g)) {
    let i = m.index + 3, depth = 0;
    for (; i < js.length; i++) {
      const c = js[i];
      if (c === "'") {
        const lit = /^'(?:[^'\\]|\\.)*'/.exec(js.slice(i))[0];
        if (!/===\s*$/.test(js.slice(m.index, i))) out.push(lit.slice(1, -1).replace(/\\(.)/g, '$1'));
        i += lit.length - 1;
      } else if (c === '/') i = js.indexOf('/', i + 1);   // a regular expression
      else if (c === '(') depth++;
      else if (c === ')') { if (!depth--) break; } else if (c === ',' && !depth) break;
    }
  }
  return out;
}
/** Every text of index.html, and its titles, placeholders and labels. */
function ofPage(html) {
  const body = html.slice(html.indexOf('<body')).replace(/<!--[^]*?-->|<script[^]*?<\/script>|<svg[^]*?<\/svg>/g, '');
  const plain = s => s.replace(/&amp;/g, '&').replace(/\s+/g, ' ').trim();
  return [...[...body.matchAll(/>([^<>]+)</g)].map(m => plain(m[1])), ...[...body.matchAll(/ (?:title|placeholder|aria-label)="([^"]+)"/g)].map(m => plain(m[1]))];
}
/** Names, signs and numbers are the same in every language. */
const same = t => !/[A-Za-z]{2}/.test(t) || ['OVR', 'Profixio', 'Genius Sports', 'Basketligan', 'http://ovdj.local', 'https://ovdj.local', 'PIN', 'OK', 'NEXT:', 'Wi-Fi'].includes(t);
export const texts = () => [...new Set([...ofCode(file('app.js')), ...ofCode(file('health.js')), ...ofCode(file('free.js')), ...ofPage(file('index.html'))])].filter(t => !same(t));

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const words = fs.existsSync(new URL(`../lang/web.${process.argv[2]}.json`, import.meta.url)) ? JSON.parse(file(`lang/web.${process.argv[2]}.json`)) : {};
  console.log(texts().filter(t => !words[t]).join('\n'));
}
