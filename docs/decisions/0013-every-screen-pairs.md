# 0013: Every screen pairs, also on the box's own Wi-Fi

- **Status:** accepted
- **Date:** 2026-12-28
- **Related issues:** #589, #584, #147, #532

## Context

The OV DJ box makes its own Wi-Fi, so that a phone can run it with nothing else around. Until now whoever was on that Wi-Fi was let in without a
PIN: its password was thought to be enough. But a Wi-Fi password is told to a whole team, stands on a label, and stays with everybody who ever
had it. With it anyone in range could stop the music, change the Wi-Fi or send the box an update file.

## Decision

- **Being on a network lets nobody in.** A screen on another computer gives the PIN once, whichever network it is on.
- **Each box makes a Wi-Fi password of its own** at its first start: 10 random letters and digits (about 49 bits). Whoever sets the box up may
  choose another.
- **The box's display shows how to get in**, since the first phone has nothing else to ask: the Wi-Fi's name and password until a screen is
  connected, and the PIN while a screen asks. Whoever can read it stands at the box, and could as well pull its plug.
- **A new way in is added to the list below and to the test**, `whoever_has_not_paired_is_refused_on_every_way_in`.

### Every way in, on the box

"Paired" is a screen that has given the PIN and sends its token. "The box itself" is a program on it.

| Way in | What | Who may use it |
|---|---|---|
| TCP 5270 | OVCP | Paired, and the box itself. Not paired: only `HELLO`, `PAIR` with a PIN, `PING`, `VERSION` and `BYE` |
| TCP 80, `/ovcp`, and `/rcp` of old | OVCP over WebSocket | The same; and not from another web page |
| TCP 80, `/sound` | The arena's sound to a desk, and its microphone | Paired with full rights, and the box itself |
| TCP 80, `POST /update` | An update file | Paired with full rights. The box also refuses a file that is not signed with a key it trusts |
| TCP 80, `/spotify/player` | Spotify's player page | The page is for everybody and does nothing by itself; its connection, `/spotify/player/ws`, needs a key that only the engine gives |
| TCP 80, everything else | The files of OV DJ Web | Everybody: it is the page that asks for the PIN. There is nothing of the arena's in them |
| TCP 22 | `ssh` | Only the user `admin`, and only if whoever wrote the card chose a password for it |
| UDP 5353 | mDNS: the name `ovdj.local` | Everybody on the network |
| UDP 67, UDP and TCP 53 | DHCP and DNS, on the box's own Wi-Fi | Everybody on the network, to get an address |
| `/run/ovdj-kit.sock` | What the engine asks the box: its Wi-Fi, an update | Programs on the box: no network leads to it |

On its Wi-Fi networks the firewall (`packaging/kit/ovdj.xml`) lets nothing else through. On another computer than the box the web port is 5271, both
listen on that computer alone until `ovcp.address` says otherwise, and MCP (5272) is off until it is turned on, on that computer alone, and asks
for a paired screen's token too.

## Consequences

- One step more for a new phone, once. It is a step that OV DJ on a laptop always had.
- **After the update, phones that a box let in before are asked for the PIN once.** `open_network` in their setup file is read and does nothing.
- **A box without a display** needs `sudo ovdj-kit pin`, by `ssh` or with a keyboard, for its first screen; so its card needs a password for
  `admin`. After that a paired screen shows the PIN.
- OVCP and the web screen are not encrypted. On the box's own Wi-Fi the network's WPA2 covers them from those who do not have its password; whoever
  has it could listen, and take a token. Encrypting them is not part of this decision.

## Where it is in the code

`ovcp/src/server.rs` (`may`, `connect`), `ovcp/src/pair.rs`, `packaging/kit/ovdj-kit` (`setup`), `packaging/kit/hardware/ovdj-panel` (`says`);
requirements RP-26, RP-205 and RP-217.
