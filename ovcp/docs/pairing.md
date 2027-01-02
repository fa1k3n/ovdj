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
  pairing, and prints it in its log while it listens beyond loopback (not with `OVDJ_PIN_IN_LOG=no` in its environment, as on a kit); an Admin's device shows one too, for the role that it chooses
  (the web screen's corner menu ⋯, "Pair another device"; OV DJ Desktop's Setup › OV DJ Engine). The new device shows "Pair this device", the operator
  types the PIN and a name, and the device gets a token that it keeps (the web screen in `localStorage`) and
  sends with every HELLO after. Five wrong PINs from one address close pairing for that address for 5 minutes, the
  next five for 10, and so on up to an hour, and 20 from all of them together close it for everybody (#924), of which one
  address counts for five at most: a PIN cannot be guessed, and one device cannot shut the others out. The paired devices get a `WARNING` each time it closes, for everybody or for one address. The wrong ones are
  counted over PINs that come and go, until a device pairs or a day has passed without one (#668).
  The log has the first few of them, and then one line a minute with how many more there were (#802).
- **A phone pairs with a QR code** (#764), on a box: an Admin's device shows it, and it holds a link, `http://ovdj.local/p/<code>`, that lets one
  device in, once, within 5 minutes (`PAIR LINK`). The code is 16 random characters (80 bits), so it cannot be guessed, wrong ones do not close
  pairing, and it is in no log. On a venue's Wi-Fi it has the box's address in place of the name, which phones are
  slow to find (#835). The link leads to the web screen with the code after `#`, which a browser sends to nobody, and the page then
  pairs with it. A link opened in plain text on a network that is not the box's own may have been heard there: its code is good no more, and
  the page says so. Who made the code decides the new device's role, and the new device is told whose device let it in.
- **A box lets a Volunteer or a Viewer in for 6 hours** (#770), and forgets it then, with nobody to remember it. Never while it is
  in use: when the 6 hours are over it is forgotten 15 minutes after it was last connected. While the box is off time counts only when the clock is
  known to be right, from the internet; else the hours stand still. An Admin lets one in for good with `KEEP`, and takes
  that back. A DJ and an Admin stay until they are forgotten (#924), also one that is given a lower role later: its 6 hours begin with `KEEP … OFF`. On an ordinary computer a device is let in for good, as ever.
- **OV DJ Desktop may pair with a password** (#763), on a box and only on its own encrypted port, 5273, never from a web page: that computer is an Admin, and stays until
  it is forgotten or the password is changed. The password is 8 to 128 characters and not one of the first that are guessed (`cracklib`). Only a salted hash of it is on the box (PBKDF2,
  600,000 rounds), and it is in no log. Wrong ones close it for a while, as with the PIN but counted for themselves: the PIN works on. Changing or
  removing it logs out the computers that came by it, but not the one that does it (#925).
- **Users have a name and a password of their own** (#925), by the same port and under the same rules; the Engine password is the first Admin's, who may say `Admin` as
  the name, or none. The role is the user's on each computer where they are in, and no time is set for it. The users are in the same file as the tokens. A user that there
  is not takes as long to refuse as a wrong password, and is refused in the same words. The wrong ones of all are counted together.
- **The tokens** are not kept, only the SHA-256 of each (#667), in `DATA/ovcp-screens.json` (mode 0600), with each device's name, its role,
  and when it was paired and last seen; `PAIRED` lists them (never the tokens) and `UNPAIR` forgets one.
- **When the connection ends while it pairs** (#1024), the device sends the same line again on the next one, with the same `REQ` id, and gets its token after all.
- **The log says why a connection ended** (#1024), after `#4 disconnected:`, and when a token is not known.
- **The WebSocket checks the Origin** of a browser page: the server's own pages (`--web`, reached by an IP address
  or the machine's own name, `NAME` or `NAME.local`), pages on the server's machine (`localhost`, 127.x, ::1), and
  the pages listed in `ovcp.origins`; any other page is refused at the upgrade with 403. A page of another name
  that is the same as the Host could be a web site whose name was pointed at the server (DNS rebinding), so it
  needs `ovcp.origins` too. A client with no Origin (not a browser) is let through: pairing covers it. TCP has no
  Origin.

**An Admin user who is not logged in anywhere** is no Admin that is left, as nobody knows that they remember their password: the last Admin that is in cannot be forgotten, logged out or made less.
But while there is such a user, or an Engine password, Engine's own PIN and code make only Volunteers, or whoever stands at the box would take it over.

**There is an Admin from the first pairing on.** The first device that pairs with Engine's own PIN is one, unless it asks for `READONLY` (the next one is then), as is one that comes by the Engine password, and a device on Engine's own
computer, whatever name it has. The only Admin cannot be forgotten or given another role, except on that computer (`sudo ovdj-kit admin NAME` on a kit).
Devices from before the roles: an admin, and one that paired by the password, is an Admin; a read-only one is a Viewer; any other is a DJ and
stays. If that leaves no Admin, it is the one of them that paired first. The file still says `readonly` for a Volunteer and a Viewer, so that an older
engine, after an update that is undone, lets them only look.

What each role may do is in [OVCP](../OVCP.md#who-may-send-what).

A proxy on the server's machine (as `clients/ovcp-web/dev/fake.mjs --proxy`) makes every device behind it local:
don't put one in front of a server that others can reach.

**Nobody is let in by the network alone** (#589), a kit's own Wi-Fi included: every way in is listed in
[decision 0014](../../docs/decisions/0014-every-screen-pairs.md), with who may use it.

**`LOCK` is something else.** It is not built (`501`). It would be about devices that are let in already: one takes a channel, and the others get `503` until it lets go. Pairing
is the step before that: whether a device is let in at all. When it is built, a lock needs a DJ.
