# Self-assessment: the software against EN 18031-1 and EN 18031-2

**Draft, 2026-12-29**, of the software on `main` at d64fe8f2. A reading of the code, its tests and the box's image by the project itself. It is **not** the full assessment that the
standard asks for: that goes through each mechanism with the standard's decision trees and tests, for every asset. The standard's text is under copyright, so the requirements
are told here in our own words; whoever completes this needs the standard.

What the marks mean is in [README.md](README.md).

## Which parts apply

| | Applies? |
|---|---|
| EN 18031-1, harm to the network | **Yes.** The box can communicate over the internet when the venue's network has it (updates of a game, Spotify) |
| EN 18031-2, personal data | **Yes, taken as such. Person** confirms. See the list below |
| EN 18031-3, money | No. The box handles no payments |
| Network monitoring and traffic control (6.7 and 6.8 in part 1) | **No, as long as the box passes nothing on.** These are for equipment that gives other devices a permanent way to the internet. Two locks, and each holds alone: the firewall, and a rule of the box's own that needs no firewall (`ovdj-kit.nft`, there before any network is). The box does not ask another network for names on behalf of its own Wi-Fi either. Supports. Tested on the image every night with NetworkManager's real shared network on virtual cards, by TCP, ping and names, also with the firewall stopped (`test-network.sh`, #669) |

### What is worth protecting

| | Where on the box |
|---|---|
| The Wi-Fi passwords, its own and the venue's | NetworkManager's files, readable by root only; the own one also on the display until a device is connected, and on the card's open part until a device has paired, if the box made it (see 6.4) |
| The paired devices: the names that people gave them, and the SHA-256 of each token, never the token | `ovcp-screens.json`, readable by the engine's user only |
| The Spotify login, with the account's name | In memory only, and gone at a restart. If the person who logged in chooses to keep it: `spotify/kept-login.json`, encrypted (ChaCha20-Poly1305) with a key made of their device's token, which the box does not have (#733) |
| The `admin` password | Only if one was chosen; kept as the system's hash |
| Players' names | In memory only, for the game followed. Never on disk or in a log (RP-50) |
| How the box has been the last hours (`HEALTH`), with the paired devices' names and signal | In memory only, and only for a DJ or an Admin. Never on disk or in a log (RP-229) |
| The play log, sessions, songs | The engine's data. Songs, teams and times |
| The settings of the network, the firewall and the updates; the public keys | The system, which is read-only, and `/etc` |

## EN 18031-1

| Clause | What it asks, in short | What the box does | State |
|---|---|---|---|
| **6.1** Access control, ACM-1 and -2 | Only those who may, reach what is protected | Nobody is let in for being on a network ([decision 0014](../docs/decisions/0014-every-screen-pairs.md)). Who has paired is Viewer, Volunteer, DJ or Admin (#846), and each command has the least role it needs in one table. Only an Admin lets in and forgets devices, and there is always one. A test tries every way in (`whoever_has_not_paired_is_refused_on_every_way_in`) | Supports |
| **6.2.1–6.2.3** Authentication | Whoever changes or reads settings shows who they are, on the network and at the box | A PIN once, then a token of 256 random bits with every connection. SSH only for `admin`, who is there only if somebody chose a password; root has none | Supports. **Person:** the button and the display ask for nothing. They are for whoever stands at the box |
| **6.2.4** Changing them | Passwords can be changed | Wi-Fi password: Setup › Network. A device can be forgotten, and pairs anew | Supports. `admin`'s is changed with `passwd` |
| **6.2.5** Default passwords | None that is shared; its own for each box and strong, or chosen at the first use | **No default or shared password.** Each box makes a Wi-Fi password at its first start: 15 random letters, about 68 bits. A chosen one that is among the first to be guessed is refused. The PIN is new every 5 minutes and after each pairing | **Person:** is a 6-digit PIN with a limit "best practice"? |
| | *The Official Journal's limit:* no presumption if the user may choose to have no password | Neither the own Wi-Fi nor the pairing can be used without one. An empty password gives a made one | Supports. **Must stay so** |
| **6.2.6** Guessing | Guessing is slowed down | Five wrong PINs from one address close pairing for it for 5 minutes, then 10, and so on up to an hour; 20 from all together close it for everybody, and the paired devices are told. SSH delays whoever fails (OpenSSH's own penalties are on) | Supports. A year of guessing without a stop has about a 4 % chance, with a warning on every device each hour. A phone that joins with WPA2 can still be listened to, and its password guessed at offline: 68 bits is what stands against that |
| **6.3.1** Updates | The software can be updated | The whole system, engine and all, with one file | Supports |
| **6.3.2** Secure updates | Only what is whole and genuine is installed | Signed with Ed25519, checked before anything is unpacked; the release key is never at GitHub ([decision 0011](../docs/decisions/0011-releases-are-signed-by-hand.md)). Older versions are refused. Goes back if the engine does not answer | Supports. **Test:** on a real box (G10). The start itself is not verified (no secure boot): whoever has the card can change it |
| **6.3.3** Automated updates | Without a person at the box, or with a person's yes | Sent from OV DJ Desktop with a person's yes; it then waits for a quiet moment by itself | Supports. The box does not itself say that there is a new version |
| **6.4** Secure storage, SSM-1 to -3 | Secrets on the box are kept whole and secret | Files for their own user only, SELinux, a read-only system. Of a device's token only the SHA-256 is kept. A password that somebody writes on the card before the first start is wiped at that start. One that the box makes is in `ovdj-label.txt`, on the part of the card that any computer reads, **until the first start after a device has paired**: the box cannot tell if it has a display, and without one that is the only way to learn it (#667). The card is not encrypted, so the Wi-Fi passwords can be read by whoever takes it out; a kept Spotify login cannot, as it is encrypted by itself | Supports in part. **Person:** four screws as physical protection of the card |
| **6.5** Secure communication, SCM-1 to -4 | What is protected is sent so that nobody reads, changes or repeats it | On the own Wi-Fi: WPA3, or WPA2 with AES for a phone that has no WPA3. Out to the internet: TLS. Between a device and the box, on every network but its own: TLS 1.2 or 1.3 with a key that the box made ([0016](../docs/decisions/0016-how-a-device-gets-in.md)). OV DJ Desktop remembers the key. What is recorded and sent again does nothing. A test on the image records both networks and looks for the PIN, the token and the update (`test-network.sh`) | Supports. A browser cannot remember the key, so the first visit is protected against who listens, not against who poses as the box. **Person:** is that enough for a phone? **Test:** an iPhone |
| **6.6** Resilience, RLM-1 | It stands up to being flooded, and comes back | Limits for lines, silent and slow connections; the engine starts again after a crash. `bench/hardening` tries it: 1200 connections, connections that never read, a full disk | Supports. **Test:** the web server's port and the whole box under a flood, on a real Pi |
| **6.7, 6.8** Monitoring, traffic control | For network equipment | Not one, see above | Not applicable. Tested by `test-network.sh` in the nightly build |
| **6.9.1, 6.9.2** Keys | At least 112 bits; made well | Tokens: 256 bits from the system's random numbers. Ed25519: about 128 bits. The Wi-Fi password: about 68 bits, the reason has to be argued: it is typed by hand from a display | **Person** |
| **6.9.3** Keys from the factory | Not the same in every box | None secret. The two update keys on the box are public halves | Supports |
| **6.10.1** Known holes | No known hole that can be used | Fedora's packages as they are on the day of the build. The crates and the image's packages are compared with RustSec and Fedora's security updates; what is found stops a release without a written reason ([how](../docs/release.md#a-hole-that-is-known)) | Supports. A hole that has no update yet is not seen. **Person:** judges what is found |
| **6.10.2** Exposed services | Only what is needed, from the factory | The four in the table below. MCP is off, SSH does not run. The other way, the box opens no connection to other devices on its networks, but for names, time, addresses and `ovdj.local` (`ovdj-kit-out.nft`, SEC-70, #918) | Supports. Both are tested by `test-network.sh` in the nightly build. Root on the box could take the rule away |
| **6.10.3** Turning services off | What is optional can be turned off | SSH, MCP and the scoreboard's input are off until asked for | Supports. **Person:** are mDNS and OVCP for OV DJ Desktop "optional"? They cannot be turned off |
| **6.10.4** Told to the user | The guide lists networks and services | In the [user guide](user-guide.md#networks-and-services) | Supports, once the guide goes with the box |
| **6.10.5** Unneeded sockets | None | Those of the Pi that are not used are inside the case | Bluetooth is off, in the Pi's own settings and in the system. **Person:** the front USB socket also takes a keyboard |
| **6.10.6** Input | What comes in is checked | OVCP is checked line by line and tested with made-up and broken commands (`fuzz.py`). An update's file is not believed before its signature. Sticks are only read, but for the play log when the box is emptied; scripts reach nothing but `ovdj` (RP-160) | Supports. **Test:** damaged music files and damaged file systems on a stick |
| **6.11** Cryptography | Best practice | Ed25519, SHA-256, WPA3 and WPA2 with AES, rustls for TLS | Supports. That the Pi's own radio offers WPA3 is not tried yet |

## What EN 18031-2 adds

Its clauses on access, updates, storage and so on are like those above, for personal data; the same gaps count.

| Clause | What it asks, in short | What the box does | State |
|---|---|---|---|
| **6.6** Logging, LGM-1 to -4 | What happens to personal data and its protection is logged, stays over a restart, with the time | The system's log is kept on the card (`Storage=persistent` in the image). It has connections, pairings, wrong pages, devices that are forgotten | Supports in part. No PIN is in it (#667). **Person:** which events are enough, and how long the log is kept. The time is right only with a network or the HAT's clock (#670) |
| **6.7** Deletion, DLM-1 | The user can delete personal data and secrets | All of it at once, with the button on the box ([how](user-guide.md#networks-and-services)), and the play log can be saved first. A test on the image looks for each secret in every file afterwards (`test-empty.sh`). One at a time: a device with `UNPAIR`, Spotify by logging out, a venue's Wi-Fi by choosing the own network | Supports. **Test:** on a real box (G15). **Person:** passwords, tokens and logs are written over before they are deleted, and the card is told what is free (`fstrim`), but older copies of a file may stay in the card itself: is that enough, as the card is not encrypted? |
| **6.8** Telling the user, UNM-1 and -2 | The user hears of changes that affect privacy, and what they mean | The notes of each release | **Person:** write it into the routine for releases, and decide how it reaches a venue |

Privacy law (GDPR) is another matter: what is told to people whose names are in the box. **Person.**

## Changes to the software

All in 1.0, by the owner on 2026-12-30. None of them is needed to give out OV DJ as a program; they are for the box.

| | Issue | Clauses | Before a box is sold? |
|---|---|---|---|
| 1 | #664 Encrypt OVCP and the web screen | 6.5 | Built. **Test:** an iPhone on a venue's network |
| 2 | #665 SECURITY.md, SBOM, a check for known holes | 6.10.1 | Built. **Person:** access to the platform for reports |
| 3 | #666 Empty a box | 6.7 in part 2 | Built. **Test:** on a real box |
| 4 | #667 Fewer secrets in plain text | 6.4 | Built. **Person:** the card itself is not encrypted |
| 5 | #668 Stronger Wi-Fi and PIN, Bluetooth off | 6.2.5, 6.2.6, 6.9, 6.10.5, 6.11 | Done, but for a try on a real box |
| 6 | #669 A test that nothing is passed on | 6.7, 6.8 | Yes. Done |

The last column is a proposal. **Person.**

If a gap stays open, or a clause is met in another way than the standard's, the standard is not followed in full, and a notified body has to take part ([README.md](README.md#how-the-box-may-be-assessed)).
