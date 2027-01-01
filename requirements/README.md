# Requirements

One file per area. A requirement is never closed or deleted.

| Status | Meaning |
|---|---|
| Draft | Written, not yet agreed. Only the owner makes it Approved |
| Approved | Agreed, not yet built |
| Implemented | Built, verification not yet passed |
| Verified | Verification (T, I, D or A) has passed |
| Deprecated | No longer applies. Keep the row and name the replacement ID if there is one |
| Retired | Applied only to the old engine or its clients, removed in #23. The row stays; name the replacement ID if there is one |

IDs are stable. Never reuse an ID. Priority: M must, S should, C could. Verification: T test, I inspection, D demonstration, A analysis.

| File | Area |
|---|---|
| [01-se-sessions.md](01-se-sessions.md) | Sessions of the old engine (Retired, but SE-16); the OVCP server's are in RP |
| [02-dc-desktop-client.md](02-dc-desktop-client.md) | Desktop client: the Qt app, a device of the OVCP server |
| [03-sp-spotify.md](03-sp-spotify.md) | Spotify: playing Spotify tracks in the OVCP server |
| [04-sd-stream-deck.md](04-sd-stream-deck.md) | Stream Deck: the Stream Deck XL, driven by the desktop app |
| [05-rw-ovcp-web.md](05-rw-ovcp-web.md) | OVCP web screen: the browser screen over OVCP |
| [06-rp-ovcp-protocol.md](06-rp-ovcp-protocol.md) | OVCP server: lanes, the lane model, mixer, connections, pairing, saved state, sessions, media, sound output, match and OVR, Spotify |
| [07-kt-box.sdoc](07-kt-box.sdoc) | KT, the box: its hardware, first start, networks, updates, display, sound, Health, emptying it, Spotify on it |
| [08-sec-security.sdoc](08-sec-security.sdoc) | SEC, security of the box, in the order of EN 18031-1 |

## Two forms, side by side

Areas 01 to 06 are Markdown tables. KT and SEC are written in [StrictDoc](https://strictdoc.readthedocs.io) (`.sdoc`, #791): plain text too, but each row has real fields and
relations, and a file for other tools (ReqIF, for DOORS or Polarion) and pages to search in are made from it. The Markdown areas are to be converted later; until then:

- **A new row** goes in the area it belongs to, in that area's form. What the box is and does as a whole is KT, what protects it is SEC, and how a part of the
  software does it is RP, DC, RW or SP as before.
- **The rules above hold for both**: the same statuses, priorities and verifications, and an ID is never used again.
- **What the row says in detail stands in one place.** A KT or SEC row says it in short and names the rows of the Markdown areas in `CARRIED_OUT_BY`. When those are converted, the names become relations.
- **From SEC to KT** there are relations already (`RELATIONS`, `TYPE: Child`): the box's row that carries out the security row.

A row in StrictDoc has these fields, in this order ([ovdj.sgra](ovdj.sgra)):

| Field | |
|---|---|
| `UID` | `KT-1`, `SEC-1`: the next free number in the file. A row stays where it belongs in the text, so the numbers need not be in order |
| `STATUS`, `PRIORITY`, `VERIFICATION` | As above |
| `CLAUSE` | SEC only: the clause of EN 18031-1 or -2, or the place in the Cyber Resilience Act, that the row helps to meet |
| `ISSUES` | `#532, #604` |
| `DECISION` | The number of a decision record, `0014` |
| `TITLE`, `STATEMENT` | A few words, and the requirement in plain words, on one line |
| `CARRIED_OUT_BY` | `RP-29, RP-217` |
| `VERIFIED_BY` | Parts with `;` between: a file, with names of tests in it in brackets if there are, or a step such as `G14 step 7` in the [acceptance test](../docs/acceptance-test.md) |
| `COMMENT` | What else there is to know |

### Check it, and make the pages

    requirements/check.py             # what the rows point at is there, and each KT-… and SEC-… that is named anywhere is a row
    requirements/check.py --drafts    # what waits for the owner

    pip install -r requirements/strictdoc.txt      # in a virtual environment; on Fedora 45 with Python 3.13 (its own 3.15 is too new for it)
    strictdoc export requirements --formats html,reqif-sdoc --output-dir build/requirements

CI does the first for every pull request, and both in the full run ([CONTRIBUTING.md](../CONTRIBUTING.md#what-ci-tests)), which keeps the pages and the ReqIF file as **requirements** among its artifacts. Open `html/index.html` there. In the ReqIF file `ReqIF.ForeignID` is the row's ID;
the file's own identifiers are new each time it is made, so match on the row's ID when it is read in a second time.
