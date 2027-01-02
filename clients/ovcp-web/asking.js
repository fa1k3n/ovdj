// What this device last asked to be paired with, a PIN or a QR code's, until its answer has come (#1024). The connection may end first, and
// then the PIN is spent and the device has no token: so the same is asked again, after a reload too, and Engine, which knows its REQ ID,
// gives the same answer.
'use strict';

class Asking {
  /** `send(cmd, id)`: a promise of the reply, which fails when the connection ends. `keep`: ms that Engine remembers its answer */
  constructor(send, keep, store = null, now = Date.now) {
    Object.assign(this, { send, keep, store, now, asked: null, flight: null });
    try { this.asked = JSON.parse(store && store.getItem('rinkdj.asked') || 'null'); } catch (e) { /* none */ }
  }

  hold(asked) {
    this.asked = asked;
    try { if (asked) this.store.setItem('rinkdj.asked', JSON.stringify(asked)); else this.store.removeItem('rinkdj.asked'); } catch (e) { /* this page alone knows it */ }
  }

  /** What has no answer yet and may still get the first one: its command, or '' */
  get late() { return this.asked && this.now() - this.asked.at < this.keep ? this.asked.cmd : ''; }

  /** It is over. A QR code that never got an answer may still be good, as it is for 5 minutes: that code, to be asked anew, or '' */
  forget() {
    const code = this.asked && Asking.byLink(this.asked.cmd);
    this.hold(null);
    return code || '';
  }

  /** The code in a command that pairs with one, or '' */
  static byLink(cmd) { return (/^PAIR (\w{16}) /.exec(cmd) || [])[1] || ''; }

  /** The reply to `cmd`. Asked twice at once, by a press and by the connection that is back, it is sent once and both get the answer. */
  async ask(cmd) {
    while (this.flight && this.flight.cmd !== cmd) {
      const r = await this.flight.reply.catch(() => null);
      if (r && r.code === 201) return r;   // it is in by the other
    }
    if (this.flight) return this.flight.reply;
    if (this.late !== cmd) this.hold({ cmd, id: Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2, '0')).join(''), at: this.now() });
    const reply = this.send(cmd, this.asked.id).then(r => { this.hold(null); return r; }).finally(() => { this.flight = null; });
    this.flight = { cmd, reply };
    return reply;
  }
}
if (typeof module !== 'undefined') module.exports = Asking;
