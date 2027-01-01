/**
 * The words on a page that are hard to read (#905): each visible text against what is painted behind it, as WCAG 2.2 reckons it.
 * Runs in the page. What is see-through is laid over what is behind it; a picture (a cover, the arena) is passed over, so words on
 * one are measured against the surface below it. What cannot be pressed is left out, as in WCAG. → ["2.66 #2aa198 on #eee8d5 "the text""]
 */
export function hardToRead(least) {
  const cv = document.createElement('canvas'); cv.width = cv.height = 1;
  const pen = cv.getContext('2d', { willReadFrequently: true });
  const rgba = c => { pen.clearRect(0, 0, 1, 1); pen.fillStyle = c; pen.fillRect(0, 0, 1, 1); const d = pen.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255]; };
  const over = (a, b) => [0, 1, 2].map(i => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
  const light = c => { const [r, g, b] = c.map(v => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const ratio = (a, b) => { const x = light(a), y = light(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
  const hex = c => '#' + c.slice(0, 3).map(v => Math.round(v).toString(16).padStart(2, '0')).join('');
  const bad = new Map(), walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) {
    const text = walk.currentNode.data.trim(), el = walk.currentNode.parentElement;
    if (!text || !/[\p{L}\p{N}]/u.test(text) || el.closest('script,style,option,:disabled,[aria-disabled=true]')) continue;
    const range = document.createRange(); range.selectNodeContents(walk.currentNode);
    const r = range.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
    if (r.width < 2 || r.height < 2 || !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    // only what lies on top: a page under a dialog is not read
    const top = document.elementsFromPoint(x, y).find(e => e === el || e.contains(el) || getComputedStyle(e).pointerEvents !== 'none');
    if (!top || !(top === el || top.contains(el) || el.contains(top))) continue;
    let ink = rgba(getComputedStyle(el).color), fade = 1;
    const sheets = [];
    for (let e = el; e; e = e.parentElement) {
      const c = getComputedStyle(e), paint = rgba(c.backgroundColor), ramp = /^linear-gradient\((?:[^,(]*,\s*)?(rgba?\([^)]*\))/.exec(c.backgroundImage);
      fade *= +c.opacity;
      if (ramp && !paint[3]) paint.splice(0, 4, ...rgba(ramp[1]));
      if (paint[3]) sheets.push(paint);
    }
    const ground = sheets.reverse().reduce((b, a) => over(a, b), [255, 255, 255, 1]);
    ink = over([ink[0], ink[1], ink[2], ink[3] * fade], ground);
    const is = ratio(ink, ground), key = `${hex(ink)} on ${hex(ground)}`;
    if (is < least && !bad.has(key)) bad.set(key, `${is.toFixed(2)} ${key} ${el.tagName.toLowerCase()}${el.id ? '#' + el.id : ''}${el.className && el.className.trim ? '.' + el.className.trim().split(/\s+/).join('.') : ''} "${text.slice(0, 30)}"`);
  }
  return [...bad.values()];
}
