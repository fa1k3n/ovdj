# Names

What a person sees has one name in English and one in Swedish, the same in OV DJ Web, OV DJ Desktop, on the Stream Deck, on the box's display, in the manual and on
ovdj.se. This is the list. Somebody who learned one of them, or helps by phone, then finds the word in the others.

- **A new name, or another one, is put here in the same pull request.** A name that a person meets is the owner's to decide; write it on the issue first.
- **A reviewer compares** the words of a pull request with this list.
- **Where** says where the word is today: Web, Desktop, *deck* (the Stream Deck's keys), *display* (the box's), *manual* and *site* (ovdj.se). A word may be missing in a
  place that has no use for it.
- **†** marks a name that the apps do not agree on yet, or that waits to be built: see [Not the same yet](#not-the-same-yet).
- The texts are in `clients/ovcp-web/lang/web.sv.json`, `clients/qt/i18n/ovdj_sv.ts` and, for what the engine says, `clients/ovcp-web/lang/engine.*.json`. Product names are in
  `clients/ovcp-web/names.js`. The protocol has words of its own, see [OVCP](../ovcp/OVCP.md).

## The parts

| English | Svenska | What it is | Where |
|---|---|---|---|
| **OV DJ** | **OV DJ** | All of it | Web, Desktop, display, manual, site |
| **OV DJ Engine, Engine** | **OV DJ Engine, Engine** | The program that plays and that everything else connects to. Never "the server", "the box" or "the computer" for it in a text that a person reads | Web, Desktop, display, manual, site |
| **OV DJ Desktop** | **OV DJ Desktop** | The program on a laptop | Web, manual, site |
| **OV DJ Web** | **OV DJ Web** | The pages in a browser, on a phone, a tablet or a computer | Web, manual, site |
| **OV DJ box** | **OV DJ box** | The hardware only. In Swedish **boxen** after the first time, never "lådan" | site |
| **device** | **enhet** | What connects to Engine: a phone, a tablet, a computer (#734) | Web, Desktop, deck, display, manual, site |
| **deck** | **deck** | A Stream Deck. Its **keys** are **knappar**. In a text about a DJ controller, a **deck** is a **däck** | Web, Desktop, deck, manual, site |

## The buses

| English | Svenska | What it is | Where |
|---|---|---|---|
| **Music** | **Musik** | The bus of the songs, as `default.toml` comes. Each app says it in its language; a name that the venue has written there stays as it is (#910) | Web, Desktop |
| **Effects** | **Effekter** | The bus of the sound effects, in the same way | Web, Desktop |

## The pages

| English | Svenska | What it is | Where |
|---|---|---|---|
| **In-game** | **Match** | The page that is used while the event is on | Web, Desktop, manual |
| **Queue** | **Kö** | In Web: the songs of every shortcut, in order. Called Planning / Planering before (#832, #919). With every game type, not only at a party | Web |
| **Set list** | **Låtlista** | In Desktop: the same songs, with the timeline, to prepare them. It keeps its name (#832) | Desktop, manual, site |
| **Media** | **Media** | The songs there are | Web, Desktop, manual |
| **Library** | **Bibliotek** | In Web's Queue: the songs to take from | Web |
| **Mixer** | **Mixer** | The levels of the lanes, the buses and the master | Desktop, manual |
| **Automation & Alerts** | **Automation & larm** | What is done by itself (**automations / automationer**) and what it tells (**alerts / larm**) | Desktop, manual. Web has only **Automations / Automationer**, in the check before the game |
| **Sessions** | **Sessioner** | What has been saved, and the game types to begin from. **A session / en session** is a saved game or evening | Desktop, manual |
| **Setup** | **Inställningar** | The settings (#842) | Web, Desktop, display, manual |
| **Game sheet** | **Matchprotokoll** | The events (**Händelser**), the line-ups and the officials (**Domare**) | Web, Desktop, manual, site |

In Setup: **Game / Match**, **Game time and match data / Matchtid och matchdata**, **Sound / Ljud**, **Network / Nätverk**, **Controllers / Kontroller**, **Look / Utseende** (with **Dark or light / Mörkt eller ljust**: **Dark / Mörkt**, **Light / Ljust**, the deck's too), and **Spotify** and
**OV DJ Engine** by their names.

## What plays

| English | Svenska | What it is | Where |
|---|---|---|---|
| **shortcut** | **genväg** | A button in In-game for a moment of the event: Home goal, Break music. Never "pad" | Web, Desktop, deck, manual |
| **lane** | **spår** | Where the songs of a shortcut lie in the Set list and the Mixer. Desktop has the word, as a lane can be there without a shortcut; Web says shortcut | Desktop, manual |
| **bus** | **buss** | A group of lanes that take turns. Buses play together | Desktop, manual |
| **song** | **låt** | Also a streaming one: **Spotify song / Spotify-låt**. "Track" and "spår" are not songs | Web, Desktop, deck, display, manual, site |
| **game type** | **matchtyp** | The shortcuts, lanes and automations that a game begins with. Issues say "preset" too; the apps do not | Web, Desktop, manual, site |
| **sound effect** | **ljudeffekt** | One short sound beside the music | Web, Desktop, deck, manual |
| **standby** | **reserv** | The sound output to change to when the other one is lost | Web, Desktop, manual |
| **output level** | **utnivå** | How loud the box's sound card is | Web, Desktop, display |
| **headphones** | **hörlurar** | What only the DJ hears. **PFL** stands beside the word in the Mixer, never alone as a name | Web, Desktop, deck, display, manual, site |

## The buttons

| English | Svenska | What it is | Where |
|---|---|---|---|
| **Fade out** | **Tona ut** | All music out, softly. Before #842 "Stop music / Stoppa musiken" | Web, Desktop, deck, manual, site |
| **Stop now** | **Stoppa nu** | All music off, at once | Web, Desktop, deck, manual |
| **Pause, Resume** | **Pausa, Fortsätt** | The song stands still, and goes on from there | Web, Desktop, deck, manual |
| **Announce** | **Speaker** | Held down while somebody speaks: the music goes down. While it is: **Announcing / Speaker på** | Web, Desktop, deck, manual, site |
| **Transition: Cut, Crossfade, On the beat** | **Övergång: Klipp, Övertoning, På takten** | How the next press comes in. Under Web's small buttons: **Cut, Fade, Beat / Klipp, Tona, Beat** (#842) | Web, Desktop, deck |
| **Hand over** | **Lämna över** | A lane lets another one take over. The thing is a **hand-over**, **överlämning** | Desktop, manual |
| **Plays on by itself** | **Spelar vidare av sig själv** | The switch on a shortcut for one song after the other | Web, Desktop |
| **Shuffle, Repeat** | **Blanda, Upprepa** | The two beside it | Web, Desktop |
| **Listen, Preview** | **Lyssna, Förhandslyssna** | Listen is in the headphones; Preview is heard in the arena | Desktop, manual |
| **Start point, End point** | **Startpunkt, Slutpunkt** | Where a song begins and ends in one lane | Desktop |
| **In point, Out point** | **Början, Slutet** | Where the song itself begins and ends, in every lane | Desktop |
| **New game** | **Ny match** | Everything from its first song, 0–0 | Web, Desktop, manual |

## What is said of how things are

| English | Svenska | What it is | Where |
|---|---|---|---|
| **Playing** | **Spelar** | The one word on a shortcut in the ordinary case (#837) | Web, Desktop, deck, manual, site |
| **Paused** | **Pausad** | It was paused, and waits | Web, Desktop, deck |
| **Next** | **Nästa** | It comes back, or takes over, after this one | Web, Desktop |
| **Next**, of a song | **Härnäst** | In the list of a shortcut's songs: this one comes at the next press | Web |
| **Covered** | **Täckt** | In the same list: another lane plays over it, and it comes back. Never on the shortcut itself (#837) | Web |
| **Ready for the game** | **Redo för matchen** | Everything a game needs is in order. **Ready / Redo** alone on the display, for an output, and where there is no game | Web, Desktop, display, manual, site |
| **On, Off** | **På, Av** | A switch | Web, Desktop, display, manual |
| **Online** | **Igång** | Engine, a site or an output answers. In Swedish "På" is a switch, so it is not used here | Web, Desktop, manual |
| **Offline** | **Ingen kontakt** | It does not answer. Also for "Not connected" | Web, Desktop, manual |

## Devices and people

| English | Svenska | What it is | Where |
|---|---|---|---|
| **pair, pairing** | **parkoppla, parkoppling** | To let a device in. Never "para ihop" | Web, Desktop, display, manual |
| **PIN** | **PIN-kod** | The six digits. On the display, which is narrow, **PIN** | Web, Desktop, display, manual, site |
| **Keep, Kept** | **Behåll, Behålls** | A device stays let in, and is not forgotten after 6 hours | Web, Desktop |
| **Forget** | **Glöm** | A device has to pair again | Web, Desktop, manual |
| **Admin, DJ, Volunteer, Viewer, Guest †** | **Admin, DJ, Volontär, Tittare, Gäst †** | What a device may do (#846). Guest is not built yet (#927) | Web, Desktop |
| **What was played** | **Vad som har spelats** | The list of every song the arena heard. On the display **play log / spellogg**, in the manual **Musikrapporten / the music report** | Desktop, display, manual |
| **Private session** | **Privat** | What is played is not written down | Desktop, manual |

## The game

| English | Svenska | What it is | Where |
|---|---|---|---|
| **the venue, the arena** | **arenan** | Where the event is. In Swedish always **arenan** | Web, Desktop, display, manual, site |
| **Game time** | **Matchtid** | The score, the period, the clock and the penalties | Web, Desktop, manual |
| **Match data** | **Matchdata** | The events and the line-ups | Web, Desktop, manual, site |
| **Scoreboard** | **Matchklockan** | The arena's own, when it is wired to Engine | Web, Desktop, site |
| **Penalty, Team penalty** | **Utvisning, Lagstraff** | A player's, and the team's | Web, Desktop, deck, manual, site |
| **Referee, Linesman** | **Huvuddomare, Linjedomare** | Together **Officials / Domare** | Web, Desktop |
| **The bench** | **Bänken** | Coaches and leaders in the line-up. "Bench tablet / Båsets platta", an example of a device's name, is the place and not the people | Web, Desktop |

## Words that are not used

| Not | But | Why |
|---|---|---|
| på tur, "Cued" | Nothing: the next song's name is there. In a sentence, and in the list of its songs: **next / härnäst** | #837: it read strangely |
| avbruten, "Covered" on a shortcut | Nothing. In a sentence, and in the list of its songs: **covered / täckt** | #837 |
| Planning / Planering, for the page in Web | Queue / Kö | #832: at a party it is open while the music plays |
| Stop music / Stoppa musiken | Fade out / Tona ut | #842: too near Stop now |
| Ställ in, for the page | Inställningar | #842: it also means to call off a game. As a verb it is right: "ställ in nivån" |
| para ihop, ihopparning | parkoppla, parkoppling | One word; the display has it too |
| screen / skärm, for what connects | device / enhet | #734. A screen is what one looks at |
| pad | shortcut / genväg | The DJ's word, not the volunteer's. A controller's own **pads / plattor** are right |
| lådan, the box, motorn, for the program | Engine | #528 |
| server | Engine | It is a word for those who build it |
| preset | game type / matchtyp | One thing, one name |
| box / låda, in Swedish | boxen | On the site |

## Not the same yet

OV DJ Web, OV DJ Desktop, Engine and the box's display say the same since #916. A word that is found to differ is put here, with what it is to be, until it is mended.

The manual and the site have the old words for Fade out, Inställningar and pairing until 1.0 is out: [ovdj.se #17](https://github.com/fa1k3n/ovdj.se/issues/17).
