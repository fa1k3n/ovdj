# 0018: The box's output level is a choice, not a slider

- **Status:** accepted
- **Date:** 2026-12-31
- **Related issues:** #736, #775, #912

## Context

The box played its sound card at full volume. That suits a professional mixer, and nothing else: it is too much for a microphone input or for earbuds.
The only way to change it was a command as root. OV DJ's own fader is no way either, as the meters are drawn after it and shrink with it.

A slider was the other choice. It can be moved by mistake in a game, and nobody can say what a place on it means to the mixer at the other end.

## Decision

- **Four choices, by what the box is plugged into:** Headphones, Mic (−40), Line (−10) and Line (+4). Line (−10) until somebody chooses.
- **They are nominal levels, as gear prints them:** the level of a normal song (−18 LUFS), not of the loudest peak. −40 and −10 are dBV, +4 is dBu.
  Headphones is a low level for earbuds, and has no number.
- **A level that the sound card cannot reach gives what the card can,** and the guide says what that is.
- **The volts are measured, not guessed:** a tone and a multimeter, in acceptance test G14. They are in one file on the box.
- **It is set once for a venue.** Fine control is the gain of the arena's mixer and OV DJ's faders.
- **Only on a box.** On a computer its own volume does it.
- **In v2 it is a switch on the back** with three positions, Mic, Line −10 and Line +4, in the analogue path after the converter (#775). The apps then show
  where it stands and cannot change it. Headphones goes, as the DJ listens on the laptop ([0019](0019-health-stays-on-the-box.md)).

## Consequences

- No further levels and no slider in the apps. Whoever needs something between turns the mixer's gain.
- OVCP has the names of the choices and no decibels: how loud each one is belongs to the box.
- The choice is kept over a restart, an update and another sound card, and every device sees it.
- From Headphones to a line the apps ask once, as somebody may have earbuds in.
- **Added 2027-01-02 (#912):** while music plays the apps ask before every step up to a line, as one slip in the list would make the arena much louder.
  The list has the level that is on until the answer is yes. Mic and Headphones are as good as equally low, so between them nothing is asked.
- In v1 the level is lowered digitally, which costs resolution, most at Mic. The switch in v2 does not have that.
- **As of 2026-12-31:** the numbers are calculated for a Sound Blaster Play! 3 and not measured. By them the card reaches neither line level, so Line (−10)
  and Line (+4) are as loud as each other on it.

## Where it is in the code

`packaging/kit/levels` (the volts), `packaging/kit/level.py`, `ovcp/src/kit.rs`, `clients/qt/qml/OutputLevel.qml` and `clients/ovcp-web/app.js`
(`drawLevel`); requirements RP-230, DC-186 and RW-52.
