# Names

What a person sees has one name in English and one in Swedish, the same in OV DJ Web, OV DJ Desktop, on the Stream Deck, on the box's display, in the manual and on
ovdj.se. This is the list. Somebody who learned one of them, or helps by phone, then finds the word in the others.

- **A new name, or another one, is put here in the same pull request.** A name that a person meets is the owner's to decide; write it on the issue first.
- **A reviewer compares** the words of a pull request with this list.
- **Where** says where the word is today: Web, Desktop, *deck* (the Stream Deck's keys), *display* (the box's), *manual* and *site* (ovdj.se). A word may be missing in a
  place that has no use for it.
- **†** marks a name that the apps do not agree on yet, or that waits to be built: see [Not the same yet](#not-the-same-yet).
- The texts are in `clients/ovcp-web/lang/web.sv.json`, `clients/qt/i18n/ovdj_sv.ts` and, for what the engine says, `clients/ovcp-web/lang/engine.*.json`. Product names are in
  `clients/ovcp-web/names.js`. The protocol has words of its own, see [OVCP](../ovcp/README.md).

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

In Setup: **Game / Match**, **Game time and match data / Matchtid och matchdata**, **Sound / Ljud**, **Network / Nätverk**, **Controllers / Kontroller**, **Look / Utseende** †, and **Spotify** and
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
| **Hand over** | **Lämna över** | A lane lets another one take over. The thing is a **hand-over**, **överlämning** † | Desktop, manual |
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
| **Ready for the game** | **Redo för matchen** | Everything a game needs is in order. **Ready / Redo †** alone on the display, for an output, and where there is no game | Web, Desktop, display, manual, site |
| **On, Off** | **På, Av** | A switch | Web, Desktop, display, manual |
| **Online †** | **Igång †** | Engine, a site or an output answers. In Swedish "På" is a switch, so it is not used here | Web, Desktop, manual |
| **Offline** | **Ingen kontakt** | It does not answer. Also for "Not connected" | Web, Desktop, manual |

## Devices and people

| English | Svenska | What it is | Where |
|---|---|---|---|
| **pair, pairing** | **parkoppla, parkoppling †** | To let a device in. Never "para ihop" | Web, Desktop, display, manual |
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
| **Penalty, Team penalty** | **Utvisning, Lagstraff †** | A player's, and the team's | Web, Desktop, deck, manual, site |
| **Referee, Linesman** | **Huvuddomare, Linjedomare †** | Together **Officials / Domare** | Web, Desktop |
| **The bench** | **Bänken †** | Coaches and leaders in the line-up. "Bench tablet / Båsets platta", an example of a device's name, is the place and not the people | Web, Desktop |

## Words that are not used

| Not | But | Why |
|---|---|---|
| på tur, "Cued" | Nothing: the next song's name is there. In a sentence: **next / härnäst** | #837: it read strangely |
| avbruten, "Covered" on a shortcut | Nothing. In a sentence: **covered / täckt** | #837 |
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

Every text that the two apps' catalogues both have (473 at 9c033e1d, `{n}` and `%1` taken as alike) was compared, and the words above looked for in Web's, Desktop's and Engine's own, and on the display.
**Left out:** two that differ in punctuation alone, one that differs in an "och", and "None" (Ingen, Inga, Inget), which follows its noun. They are mended in
[#916](https://github.com/fa1k3n/ovdj/issues/916). A row is taken away here when **every** place it names is mended. The last column is what it is to be.

| | Web | Desktop | Is to be |
|---|---|---|---|
| Pairing, in Swedish | Parkoppla; but "Para ihop en enhet till" where the PIN page tells of Desktop's button. Engine's `pairing.unreadable`: "para ihop enheterna igen" | Para ihop, ihopparning; but "Parkopplade enheter" and "⋯ › Parkoppla en enhet till" | Parkoppla, in all of them at once |
| Wrong PINs | efter felaktiga PIN-koder | efter fel PIN-koder | efter fel PIN-koder. "För många felaktiga PIN-koder" is right, and so is the display's "För många felaktiga PIN" |
| The display's word when a box is ready | Redo för matchen | Redo för matchen | Redo. The display (`ovdj-panel`) says Klar |
| "Newest at the bottom", over the events | Nyast längst ner | Den nyaste längst ner | Nyast längst ner |
| It answers ("Online") | På | Igång | Igång |
| It does not ("Not connected") | Ingen kontakt; but "Inte ansluten" in the list of devices | Inte ansluten, also "till Engine" | Ingen kontakt, "med Engine". "Inte ansluten" is right for what has a cable, as the Stream Deck |
| The page for how it looks | Screen / Skärm, in it Skin / Utseende | Look / Utseende | Look / Utseende |
| The light look | Solarized light / Solarized ljus | Light / Ljust; but "Solarized Light / Solarized ljust" for the deck's look (`DeckPanels.qml`) | Light / Ljust |
| Referee, Linesman | Domare, Linjeman | Huvuddomare, Linjedomare | Huvuddomare, Linjedomare |
| A team penalty | Lagutvisning | Lagstraff | Lagstraff |
| The bench | Bänken | Bänk | Bänken |
| The score | Ställningen | Ställning | Ställning |
| The line-up is not out yet | har inte lämnat laguppställningen | har inte lagt ut laguppställningen | har inte lagt ut laguppställningen |
| Events not read out yet | inte lästa | olästa | olästa |
| Teams set | Lagen är satta | Lagen är inställda | Lagen är inställda |
| Use these teams | Använd lagen | Använd de här lagen | Använd de här lagen |
| The size of the shortcuts' text | Genvägarnas text | Genvägstext | Genvägarnas text |
| Other officials | ANNAT | ÖVRIGT | ÖVRIGT |
| No hand-over set | Ingen lämning | Ingen överlämning | Ingen överlämning |
| While somebody speaks | när speakern talar | när speakern pratar | när speakern talar |
| At once | direkt | genast | direkt |
| The button that ends a guide or a choice | Klart | Klar | Klar |
| The field that finds a song | Filter / Sök | Search / Sök | Search / Sök. Desktop's button **Filter** is another thing, and right |
| A song on Spotify | Spotify track / Spotifylåt. In Engine's English: `refused.link`, `refused.no_mark`, `spotify.account` | Spotify track / Spotify-låt. In English also "Here you hear the Spotify track you picked." and "Not a track of Spotify's" | Spotify song / Spotify-låt. The Swedish of the sentences is right |
| No song started by a press | the Swedish leaves out "in the last hour" and "in this game" | has them | with them |
| An output is lost | är borta | försvann | är borta, while it is. "Försvann" is right for what is over: "Ljudet försvann på A – bytte till B", and "försvann 20:14, tillbaka efter 3 s" |
| An output is not found | hittas inte; "Ljudet hittas inte: …" | hittades inte; "Ljudutgången saknas: …" | hittas inte; "Ljudutgången hittas inte: …" |
| Shortcuts that a game type takes away | FÖRSVINNER | Borta | Försvinner |
| The password | Lösenord för … | Lösenord till … | Lösenord till … |
| Engine password, in Swedish | Engines lösenord | Engine-lösenord, Engine-lösenordet; but "Engines lösenord" in one place | Engines lösenord |
| "%" in Swedish | 40 % | 40%, and both ways | 40 % |
| "…" in Swedish | after a space: Ladda … | without: Ändra…, and both ways | after a space |
| Nothing is cued | Ingen låt på tur | Ingen låt på tur | Ingen låt härnäst |
| "Cued", "på tur", elsewhere | Cued / På tur; Cued and coming up / På tur och därefter | Låtarna på tur: …; låtarna som är på tur möts; den färgade är på tur | Next / Härnäst; Next and after it / Härnäst och därefter; Låtarna härnäst: …; låtarna härnäst möts; den färgade är härnäst |
| A covered lane | In a sentence, Engine's `gametype.stop_music`, which both show: avbruten. As a word of its own, Covered / Avbruten: on a song's frame on Queue, and in the list of a shortcut's songs | övertäckt, in a sentence | In a sentence **täckt**. As a word of its own **Covered / Täckt**: in these two lists, unlike on a shortcut (#837), nothing else says why the song is there |
| A shortcut without a name, in English | – | Pad / Genväg (`ovcpgame.cpp`) | Shortcut / Genväg |
| The heading over the shortcuts after a game type | THE PADS AFTER / GENVÄGARNA EFTERÅT | The lanes after / Spåren efteråt | The shortcuts after / Genvägarna efteråt |
| "box" in English, where the Swedish says Engine or here | "when the box restarts", "Once for each box.", "Keep me logged in on this box" | the same | "when Engine restarts", "Once for each Engine.", "Keep me logged in here" |
| The address in the line at the bottom | – | Server … | Engine … |
| The desks' headphones, in Swedish | – | Hörlurarna vid skärmarna | Hörlurarna vid datorerna |

The manual and the site have the old words for Fade out, Inställningar and pairing until 1.0 is out: [ovdj.se #17](https://github.com/fa1k3n/ovdj.se/issues/17).
