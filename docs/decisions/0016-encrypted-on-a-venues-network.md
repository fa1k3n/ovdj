# 0016: On a venue's network a box is spoken to encrypted, with a certificate of its own

- **Status:** accepted
- **Date:** 2026-12-31
- **Related issues:** #664, #648, #589, #763

## Context

A box can be on the venue's network, by Wi-Fi or by cable, where others are too. Until now everything between a device and the box went there in
plain text: whoever could listen could take a paired device's token, or the PIN, and then run the music. The Cyber Resilience Act and EN 18031 ask
that what is protected is not sent so.

An encrypted web page needs a certificate. One that every browser trusts has to be for a name on the internet, and has to be renewed over the
internet every few months. A box may stand for a season without internet, and `ovdj.local` is no name on the internet.

## Decision

The owner's answers on #664, of 2026-12-31.

- **On every network that is not its own, a box takes only encrypted connections.** OVCP is on TCP 5273, the web screen with its OVCP, sound and
  update upload on 443. Port 80 has only a page that says where to go; it asks for nothing.
- **On its own Wi-Fi plain text will do still.** WPA3 or WPA2 encrypts the air there, only the box's own devices are on it, and a phone is in at the
  first try without a warning. The encrypted ports are open there too, and OV DJ Desktop uses them.
- **The box makes its certificate itself**, with a key that is made on it and never leaves it. The certificate is made anew when it is soon too
  old; the key stays until the box is emptied.
- **OV DJ Desktop remembers the key** from when it paired, and sends nothing to what has another one. A person says whether the box was wiped.
- **A browser cannot remember it so.** It warns the first time, and the person goes past the warning. That protects against whoever listens. It does
  not protect the first visit from somebody who poses as the box.
- **An iPhone that refuses the connection** after the warning is used on the box's own Wi-Fi, and OV DJ Web says so.
- **A token is good only for the kind of way it was given on.** One that went in plain text on the own Wi-Fi opens nothing on the venue's network.
- **Every device pairs once more after the update,** as its token may have been heard.
- **Only a box does this** (`OVDJ_SECURE` in its service). OV DJ Engine on a computer listens to that computer alone until somebody chooses otherwise.

## Consequences

- A phone that is used both on the box's own Wi-Fi and at the venue gives the PIN once on each: to a browser they are two sites.
- Admins, who may read the list of what was played, are made again after the update.
- An older OV DJ Desktop reaches a box with this only on the box's own Wi-Fi.
- An MCP client or another program on another computer reaches a box encrypted, or not at all.
- If the own address or port of the box is changed by hand, `OVDJ_SECURE` has to follow. If it cannot be read, the engine does not start; if the
  encrypted ports are taken, the music goes on and other networks are shut out.
- Whether an iPhone takes the connection is not known until the owner has tried it (`clients/ovcp-web/dev/iphone/try.sh`).

## Where it is in the code

`ovcp/src/secure.rs`, `ovcp/src/server.rs` (`SecureDoor`), `ovcp/src/pair.rs` (`by_way`), `packaging/kit/ovdj-engine-kit.conf`, `ovdj.xml` and
`ovdj-cable.xml`; `clients/qt/src/ovcpclient.cpp` (`onEncrypted`), `clients/qt/sound/src/secure.rs`; `clients/ovcp-web/app.js` (`why`);
requirements RP-232, DC-188, DC-189 and RW-54.
