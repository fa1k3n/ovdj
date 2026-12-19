# SD: Stream Deck

The engine drives a Stream Deck XL (32 keys, 8 × 4) plugged into the computer it runs on. The deck is one more controller: it shows the game's state and sends the same commands as the others.

| ID | Requirement | Pri | Ver | Status |
|----|-------------|-----|-----|--------|
| SD-01 | The engine finds a Stream Deck XL when it starts or when it is plugged in later, and finds it again after it is unplugged and plugged back, without a restart. | M | D | Implemented |
| SD-02 | The engine runs as usual without a Stream Deck. Every controller shows whether a deck is connected. | M | T | Implemented |
| SD-03 | The default layout has a key for each of the first eight slots in the top row; Fade out, Pause or Play, Next and Auto-advance; +1 and −1 for each team; the clock and the period; and the track that plays, with its time left. | M | T | Implemented |
| SD-04 | A slot's key shows its icon, its name and its colour, and the track that comes next. The key of the slot that plays is lit. A slot whose tracks have all played is gray. | M | T | Implemented |
| SD-05 | The keys follow a change made on any controller within a second. | M | T | Implemented |
| SD-06 | A key press acts within 100 ms. New game is a key that must be held for 2 seconds. | M | T | Implemented |
| SD-07 | The deck uses the engine's skin (LCARS, Solarized Dark or Solarized Light), set on any controller, and its brightness can be set. | S | T | Implemented |
| SD-08 | The Deck view of the web and desktop clients shows the same keys as the deck and can press them, also when no deck is plugged in. | S | T | Implemented |
| SD-09 | The package installs a udev rule, so that the engine's user can use the deck without root. | M | I | Implemented |
| SD-10 | The key pictures and the layout are tested without a deck. | M | I | Implemented |

**Verification (2026-12-19, Fedora 45):**
- Engine unit tests (`deck/`): the layout, the key commands, the hold and the key pictures in every skin.
- Robot suite `08_deck.robot`: 7 tests, with no deck plugged in.
- Not yet tried on a real Stream Deck XL: SD-01, the device part of SD-06, and SD-09.
