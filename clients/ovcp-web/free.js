// OV DJ is free software (#991): where the source of the version that runs is, and how to run one's own on the box. The box says the
// address itself, as its image was built to; it is shown in full, since a phone on the box's own Wi-Fi may have no internet to open it with.
'use strict';

const FreeSoftware = {
  ours: 'https://github.com/fa1k3n/ovdj',

  /** What the card says. `update`: the box's, as Engine tells it; null where Engine is on no box */
  says(update) {
    if (!update) return { box: false, source: this.ours, own: '' };
    const source = /^https:\/\/[!-~]+$/.test(update.source || '') ? update.source : '';
    const at = /^(https:\/\/github\.com\/[^/]+\/[^/]+)\/tree\/([^/]+)$/.exec(source);
    return { box: true, source, own: at ? `${at[1]}/blob/${at[2]}/packaging/kit/YOUR-OWN.md` : `${this.ours}/blob/main/packaging/kit/YOUR-OWN.md` };
  },

  draw($, update) {
    const s = this.says(update);
    for (const [id, to] of [['freesource', s.source], ['freeown', s.own]]) {
      $(id).hidden = !to;
      $(id).textContent = to;
      if (to) $(id).href = to; else $(id).removeAttribute('href');
    }
    $('freeunknown').hidden = !!s.source;
    $('freebox').hidden = $('freeparts').hidden = !s.box;
  },
};
if (typeof module !== 'undefined') module.exports = FreeSoftware;
