// A row that goes on past the screen shows it (#911): an arrow at the end where there is more, which goes there. `.subwrap` in
// style.css fades the row under the arrow.
'use strict';

/** `row` scrolls sideways, and its parent holds it and the two arrows. → look again, for when what is in the row changes */
function showsMore(row, back, onward) {
  const look = () => {
    const left = row.scrollLeft, over = row.scrollWidth - row.clientWidth;
    row.parentNode.classList.toggle('less', left > 8);
    row.parentNode.classList.toggle('more', over - left > 8);
  };
  const go = way => () => row.scrollBy({ left: way * row.clientWidth * 0.7, behavior: 'smooth' });
  row.addEventListener('scroll', look, { passive: true });
  new ResizeObserver(look).observe(row);
  back.onclick = go(-1); onward.onclick = go(1);
  return look;
}
