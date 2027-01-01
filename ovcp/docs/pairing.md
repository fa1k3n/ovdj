# Pairing

The commands are in [OVCP](../OVCP.md#pairing).

Anyone on the arena's Wi-Fi could otherwise play anything, delete sessions or start a new game (#5). So:

- **The server listens on 127.0.0.1 only** unless told otherwise (`--listen 0.0.0.0:5270`, `--ws 0.0.0.0:5271`, or
  `ovcp.address`). A connection from the server's own machine (loopback) is trusted and never asked anything.
- **A box takes only encrypted connections on a network that is not its own** (#664, [decision 0016](../../docs/decisions/0016-how-a-device-gets-in.md)).
  `OVDJ_SECURE=tcp=0.0.0.0:5273,web=0.0.0.0:443,plain=10.42.0.1/24` in the environment turns it on: OVCP over TLS on the first port, all that the
  web port has over TLS on the second, and plain text only from this computer and from devices on the network `plain`, which come to that address.
  The certificate is the engine's own, in `ovcp-secure.json`; a client remembers the key in it (SHA-256 of the public key). A token
  is good only for the kind of way, encrypted or not, that it was given on. Without `OVDJ_SECURE` nothing of this is there, nor the 6 hours and the password (#763, #770). The tests make the hours short with
  `OVDJ_LEASE=SECONDS,AWAY`.
- **Another device pairs once.** The server makes a 6-digit PIN, new every 5 minutes and after each
  pairing, and prints it in its log while it listens beyond loopback (not with `OVDJ_PIN_IN_LOG=no` in its environment, as on a kit); a trusted or paired device shows it too
  (the web screen's corner menu ⋯, "Pair another device"; OV DJ Desktop's Setup › OV DJ Engine). The new device shows "Pair this device", the operator
  types the PIN and a name, and the device gets a token that it keeps (the web screen in `localStorage`) and
  sends with every HELLO after. Five wrong PINs close pairing for 5 minutes, the
  next five for 10, and so on up to an hour, so a PIN cannot be guessed; the paired devices get a `WARNING` each time. The wrong ones are
  counted over PINs that come and go, until a device pairs or a day has passed without one (#668).
  The log has the first few of them, and then one line a minute with how many more there were (#802).
- **A phone pairs with a QR code** (#764), on a box: a paired device shows it, and it holds a link, `http://ovdj.local/p/<code>`, that lets one
  device in, once, within 5 minutes (`PAIR LINK`). The code is 16 random characters (80 bits), so it cannot be guessed, wrong ones do not close
  pairing, and it is in no log. On a venue's Wi-Fi it has the box's address in place of the name, which phones are
  slow to find (#835). The link leads to the web screen with the code after `#`, which a browser sends to nobody, and the page then
  pairs with it. A link opened in plain text on a network that is not the box's own may have been heard there: its code is good no more, and
  the page says so. Who made the code decides whether the new device may only look, and the new device is told whose device let it in.
- **A box lets a device in for 6 hours** (#770) when it came with a PIN or a QR code, and forgets it then, with nobody to remember it. Never while it is
  in use: when the 6 hours are over it is forgotten 15 minutes after it was last connected. While the box is off time counts only when the clock is
  known to be right, from the internet; else the hours stand still. `KEEP` lets a device in for good, and takes that back. The one that keeps is itself
  kept, or any device with full access while none is. An admin is always kept. On an ordinary computer a device is let in for good, as ever.
- **OV DJ Desktop may pair with a password** (#763), on a box and only on its own encrypted port, 5273, never from a web page: that computer is kept until
  it is forgotten. The password is 8 to 128 characters and not one of the first that are guessed (`cracklib`). Only a salted hash of it is on the box (PBKDF2,
  600,000 rounds), and it is in no log. Wrong ones close it for a while, as with the PIN but counted for themselves: the PIN works on. Changing or
  removing it forgets nobody.
- **The tokens** are not kept, only the SHA-256 of each (#667), in `DATA/ovcp-screens.json` (mode 0600), with each device's name, whether it is read
  only, and when it was paired and last seen; `PAIRED` lists them (never the tokens) and `UNPAIR` forgets one.
- **The WebSocket checks the Origin** of a browser page: the server's own pages (`--web`, reached by an IP address
  or the machine's own name, `NAME` or `NAME.local`), pages on the server's machine (`localhost`, 127.x, ::1), and
  the pages listed in `ovcp.origins`; any other page is refused at the upgrade with 403. A page of another name
  that is the same as the Host could be a web site whose name was pointed at the server (DNS rebinding), so it
  needs `ovcp.origins` too. A client with no Origin (not a browser) is let through: pairing covers it. TCP has no
  Origin.

A proxy on the server's machine (as `clients/ovcp-web/dev/fake.mjs --proxy`) makes every device behind it local:
don't put one in front of a server that others can reach.

**Nobody is let in by the network alone** (#589), a kit's own Wi-Fi included: every way in is listed in
[decision 0014](../../docs/decisions/0014-every-screen-pairs.md), with who may use it.

**`LOCK` is something else.** It is not built (`501`). It would be about devices that are let in already: one takes a channel, and the others get `503` until it lets go. Pairing
is the step before that: whether a device is let in at all.
