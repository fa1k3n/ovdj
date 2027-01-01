# 0015: OV DJ Web runs a game and sets up a box; OV DJ Desktop also prepares

- **Status:** accepted
- **Date:** 2026-12-31
- **Related issues:** #759, #803, #822, #733, #737, #765, #766, #767, #768, #919

## Context

OV DJ Desktop can do more than OV DJ Web. Nothing said which of the differences were meant, so each of them could be taken for a fault, or a real
fault for something meant. A box also changed what is asked of OV DJ Web: it may be all there is, with no laptop near.

The other choice was that both can do everything. It was not taken: to cut songs and arrange a set list needs a large display, a mouse and time,
and every page made twice is a page to keep twice.

## Decision

- **OV DJ Web (phone, tablet)** has everything needed **during a game**, and what a **box needs to be set up without a laptop**:
  - In-game, the faders, Announce and Stop;
  - the score and the clock by hand;
  - pairing;
  - on a box: Network, Output level, the first-start guide, Health and the Spotify login.
- **OV DJ Desktop** has all of that, and the **preparation**: the media library and its edits (cuts, level points, covers), the set list, game types,
  sessions, automations, controllers, the timeline and the OVCP terminal.
- **What is missing in OV DJ Web is a defect only if a game, or a box without a laptop, needs it.** Missing preparation is by design.
- What OV DJ Web has and Desktop lacks is a defect too, unless it is about the phone or the browser itself.

## Left out of OV DJ Web by design

From a check of both apps, page by page, on 2026-12-31.

| What only OV DJ Desktop has | Instead, in OV DJ Web |
|---|---|
| Set list: timeline, the card, undo, a lane's settings | **Queue** (named Planning at first, #919) has its Covers alone: songs are put on the shortcuts, moved and taken away, and a shortcut plays on by itself, in any order (shuffle) or over again (repeat); what Stop does and PFL are Desktop's (an exception, see below). Media adds a song last in a lane, and takes one away |
| Media: search by style and tempo, In and Out, level points, sponsors | A list with a filter |
| Sessions; venues and plans for home; making a game format | New game, loading and saving a game type, choosing among the formats there are |
| Automations and their settings | They run in Engine all the same, and their alerts are shown. One cannot be turned off |
| In-game's own arrangement, and a shortcut that does several things | A shortcut for each lane, the highest first. It is the Desktop's part of a game type ([0003](0003-game-types-belong-to-the-screen.md)) |
| The wrestling card | The wrestlers are ordinary lanes ([0008](0008-no-commands-for-the-wrestling-card.md)) |
| Other lengths of a transition | Cut, Crossfade 4 s and On the beat, 8 beats |
| Headphones (PFL), the microphone, Test sound, songs played by the computer itself when Engine is gone | – : they need the computer's own sound |
| Stream Deck, MIDI controllers, ShuttlePRO | – |
| Equally loud songs, on or off and how loud | It is as Engine has it |
| Admin and the list of what was played | – : it is read after a game |
| Looking for a new version for a box | An update file can be sent, and a USB stick works |
| The OVCP terminal | – |

OV DJ Web keeps the few things it has for preparation (Media, sound effects, game types). They are not a reason to add the rest.

**An exception** (the owner, 2026-12-31, [#803](https://github.com/fa1k3n/ovdj/issues/803)): songs may be arranged on the shortcuts in OV DJ Web, as covers, and how each shortcut plays is set there
([#822](https://github.com/fa1k3n/ovdj/issues/822)). It is an
easy way in for a parent with a tablet or a phone. Songs are not edited there (cuts, level points, covers), and the timeline and the rest of the
preparation stay in OV DJ Desktop.

## Consequences

- A new function is placed by this first: does a game, or a box without a laptop, need it? Then it is built in both apps. If not, it
  belongs in OV DJ Desktop alone.
- Someone with only a box and a phone plays a game with what is on the box. A game of their own is prepared on a computer.
- The gaps that the check found are defects in 1.0: no faders ([#765](https://github.com/fa1k3n/ovdj/issues/765)) and no next period
  ([#766](https://github.com/fa1k3n/ovdj/issues/766)) in OV DJ Web; OV DJ Desktop does not keep the computer awake
  ([#767](https://github.com/fa1k3n/ovdj/issues/767)); both apps can forget another device since [#768](https://github.com/fa1k3n/ovdj/issues/768).
  Health (#737) and the Spotify login (#733) had their issues already.

## Where it is in the code

`clients/ovcp-web/` and `clients/qt/`; [requirements/05](../../requirements/05-rw-ovcp-web.md) (RW) and
[requirements/02](../../requirements/02-dc-desktop-client.md) (DC).
