# 0016: How a device gets in to a box: encrypted, by PIN, QR code or password, and for how long

- **Status:** accepted
- **Date:** 2026-12-31
- **Related issues:** #664, #763, #764, #768, #770; #589, #648

This is the one record of how a device gets in to a box, as a whole. [0014](0014-every-screen-pairs.md) still holds: every device pairs, on every
network, and it has the list of every way in.

| Part | Issue | State on 2026-12-31 |
|---|---|---|
| What is sent on a venue's network is encrypted | #664 | Built |
| OV DJ Desktop may pair by an Engine password | #763 | Built |
| A device that is in lets a phone in by a QR code | #764 | Built |
| A device paired by PIN or QR code is forgotten after 6 hours | #770 | Built |

## Context

A box can be on the venue's network, by Wi-Fi or by cable, where others are too. Until now everything between a device and the box went there in
plain text: whoever could listen could take a paired device's token, or the PIN, and then run the music. The Cyber Resilience Act and EN 18031 ask
that what is protected is not sent so.

An encrypted web page needs a certificate. One that every browser trusts has to be for a name on the internet, and has to be renewed over the
internet every few months. A box may stand for a season without internet, and `ovdj.local` is no name on the internet.

There was also one way in only, the PIN, and it was for good. The DJ's own laptop had to be paired by somebody who stood at the box. A volunteer's phone,
there for one game, stayed paired until somebody thought of taking it away.

## Decision

The owner's, of 2026-12-31, on the four issues.

### Who gets in, how, and for how long

| | OV DJ Desktop | Phone or tablet (OV DJ Web) | How long |
|---|---|---|---|
| **PIN**, read at the box or on an Admin's device | Yes | Yes | By the role it gives |
| **QR code**, on an Admin's device, or on the box's display | No | Yes, one phone for each code | By the role it gives |
| **Engine password** | Yes | **No** | Until it is forgotten, or the password is changed |
| **A user's name and password** | Yes | **No** | Until it is forgotten, or the password is changed |

- **The password is for OV DJ Desktop only** (#763). It is taken only on OV DJ Desktop's own connection, the encrypted port 5273, and never on the web
  screen's. It is set in OV DJ Desktop, in the guide of the first start or in Setup › OV DJ Engine, and goes when the box is emptied. Five wrong
  tries close the password for a while, and not the PIN. To change or remove it logs out those who came by it, but not the one who changes it
  (#925, the owner's of 2027-01-01: a password is mostly changed because somebody should not be in any more; until then it forgot nobody).
- **A QR code is a PIN that nobody has to type** (#764): for one phone, and for 5 minutes at most.
- **A Volunteer or a Viewer is let in for 6 hours** (#770), with no setting for it. An Admin can keep one for good, and undo that.
  A device is never thrown out while it is in use: it is forgotten when it has been away for 15 minutes, so that a phone in a pocket is not.
- **Only an Admin lets in, keeps and forgets** (#830): a visitor's phone cannot make itself stay, nor let others in.
- **The PIN or the code carries the role** (#846, the owner's of 2027-01-01): DJ, Volunteer or Viewer, chosen by the Admin who shows it. A DJ stays until
  forgotten. The box's own PIN and code make an Admin while there is none, and Volunteers after that. The Engine password makes an Admin.
- **Users have a name and a password of their own** (#925), for OV DJ Desktop, by the same door and under the same rules as the Engine password, which is
  the first Admin's. The role is the user's, on each computer where they are logged in. The log says by user who did what to the devices, the users, the
  passwords, the network, the venues and updates, and not each song.
- **An Admin user who is not logged in anywhere is no Admin that is left** (#925): nobody knows that they remember the password. But while there is
  one, or an Engine password, the box's own PIN and code make nobody an Admin, or whoever stands at the box would take it over.
- **There is always an Admin.** The only one can be forgotten or changed on the box itself alone.
- **Whoever stands at the box can reset all of this** (#926): the button, held for 5 seconds at the start and again for a yes, or `sudo ovdj-kit
  reset-logins`, takes away the password, the users and the devices, and nothing else but the Spotify login. The Wi-Fi's password and the system's
  users are not logins of OV DJ, and stay. The box's key stays too, so OV DJ Desktop knows the box. Held for 20 seconds it is everything (#666).
- **While the box is off without internet the 6 hours stand still**, as it does not know how long it was off.
- **Both apps list the devices** (#768), each with its time and how it came, and forget any of them.

### What is sent

- **On every network that is not its own, a box takes only encrypted connections.** OVCP is on TCP 5273, the web screen with its OVCP, sound and
  update upload on 443. Port 80 only leads on to 443, at the box's address (#835); it asks for nothing.
- **On its own Wi-Fi plain text will do still.** WPA3 or WPA2 encrypts the air there, only the box's own devices are on it, and a phone is in at the
  first try without a warning. The encrypted ports are open there too, and OV DJ Desktop uses them.
- **The box makes its certificate itself**, with a key that is made on it and never leaves it. The certificate is made anew when it is soon too
  old, and never because the box's clock is behind (#834); the key stays until the box is emptied.
- **OV DJ Desktop remembers the key** from when it paired, and sends nothing to what has another one. A person says whether the box was wiped.
- **The certificate does not name the venue's address** (#835). That would not take the warning away, and a new address would bring it back.
- **A browser cannot remember it so.** It warns the first time, and the person goes past the warning. That protects against whoever listens. It does
  not protect the first visit from somebody who poses as the box.
- **An iPhone that refuses the connection** after the warning is used on the box's own Wi-Fi, and OV DJ Web says so.
- **A token is good only for the kind of way it was given on.** One that went in plain text on the own Wi-Fi opens nothing on the venue's network.
- **Every device pairs once more after the update,** as its token may have been heard.
- **Only a box does this** (`OVDJ_SECURE` in its service). OV DJ Engine on a computer listens to that computer alone until somebody chooses otherwise.

## Consequences

- A phone that is used both on the box's own Wi-Fi and at the venue gives the PIN once on each: to a browser they are two sites.
- After that update the first device that pairs is the Admin, and gives the others their roles.
- An older OV DJ Desktop reaches a box with this only on the box's own Wi-Fi.
- An MCP client or another program on another computer reaches a box encrypted, or not at all.
- If the own address or port of the box is changed by hand, `OVDJ_SECURE` has to follow. If it cannot be read, the engine does not start; if the
  encrypted ports are taken, the music goes on and other networks are shut out.
- **A full card or a damaged key file does not stop the music.** What cannot be read is made anew. What cannot be written is used until the engine
  stops, and made again at the next start; OV DJ Desktop then asks whether it is the same box.
- Whether an iPhone takes the connection is not known until the owner has tried it (`clients/ovcp-web/dev/iphone/try.sh`).

## Where it is in the code

`ovcp/src/secure.rs`, `ovcp/src/server.rs` (`SecureDoor`), `ovcp/src/pair.rs` (`by_way`), `packaging/kit/ovdj-engine-kit.conf`, `ovdj.xml` and
`ovdj-cable.xml`; `clients/qt/src/ovcpclient.cpp` (`onEncrypted`), `clients/qt/sound/src/secure.rs`; `clients/ovcp-web/app.js` (`why`);
requirements RP-232, DC-188, DC-189 and RW-55. That is #664. The 6 hours and the password (#763, #768, #770): `ovcp/src/pair.rs`,
`ovcp/src/password.rs`, `clients/qt/src/paireddevices.cpp`, `clients/ovcp-web/app.js` (`readDevices`); RP-238, RP-239, DC-194, DC-195 and RW-62.
QR codes (#764): RP-233, RP-234, DC-191 and RW-57.
