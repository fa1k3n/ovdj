# UI review of OV DJ Web and OV DJ Desktop (#843)

Reviewed on main at `adf46fb0`, 2027-01-01, by the four tasks in the issue. I judged the running apps, without reading other issues, decisions or requirements.

**In short:** the main path works. Pairing by QR code, playing and stopping a goal song, Speaker and the first-start guide were all easy to follow, and the music can be stopped from every page. Two findings can block a game, 17 confuse, and 11 are polish. Fix these first: **B1** (one tap locks a phone out), **B2** (shortcut names cut in half), **C1** (a double tap silences the goal song) and **C2** (Load seems to do nothing on a phone).

| | Finding | Where |
|---|---|---|
| B1 | "Forget this device" locks the device out at one tap | Web |
| B2 | The shortcuts' names are cut in half on some upright tablets | Web, tablet |
| C1 | A double tap starts the goal song and stops it again | Web |
| C2 | Load on a game type seems to do nothing | Web, phone |
| C3 | Planning's covers lie on top of Media | Web |
| C4 | The light look has too little contrast, the game clock too | Web |
| C5 | The check says the songs are in order with six of seven shortcuts empty | Web, Desktop |
| C6 | The icons lie on the shortcuts' names | Desktop |
| C7 | Paired devices has no background | Web, tablet |
| C8 | The connection dot covers the away team's name | Web, phone |
| C9 | Next period acts at one tap and has no way back | Web |
| C10 | The three transition buttons have no words | Web, Desktop |
| C11 | English in the Swedish app | Web, Desktop |
| C12 | Half of Setup's pages are out of sight | Web, phone |
| C13 | Output level jumps to the loudest without asking, except from Headphones | Web, Desktop |
| C14 | A notice covers Stop music and part of Stop now | Web, phone |
| C15 | The address in the guide cannot be read | Web |
| C16 | "Sound output lost" does not say what to do | Web, Desktop |
| C17 | The same thing has different names in Web and Desktop | both |

## Blocks a game

### B1. "Forget this device" locks the device out at one tap
![The menu, and the screen after one tap](b1-forget.png)

- **Where:** Web, ⋯ menu, right under "Paired devices".
- **What goes wrong:** somebody reaches for "Paired devices", hits the line under it, and the phone that runs the game asks for a PIN. Nothing was asked first. They now need a PIN from another device or from Engine, in the middle of the game. Music that plays goes on, and this phone cannot stop it.
- **Suggestion:** ask first ("This phone must be paired again to play music"), as Paired devices already does when it forgets another device. Move the line away from "Paired devices".

### B2. The shortcuts' names are cut in half on some upright tablets
![Game sheet open, and collapsed](b2-names-cut.png)

- **Where:** Web at 820 × 1180, 16 shortcuts, Game sheet collapsed. All 16 names show 14 of their 27 px, at every text size.
- **How often:** it depends on the height the page gets. At 820 px wide, heights up to 1172 and 1280 are fine, and 1180 to 1240 are cut. At 834 px wide, 1186 to 1210 are cut. An iPad whose status bar takes some of the height may escape it; a tablet in full screen may not. I have not tried a real tablet.
- **What goes wrong:** the operator folds the Game sheet away to get *bigger* buttons and can no longer read them, and presses the wrong one.
- **Suggestion:** use the compact shortcut (icon beside the name) until the tall one fits. Test a range of heights, not only device sizes.

## Confuses

### C1. A double tap starts the goal song and stops it again
![Goal song playing, and after the second tap](c1-double-tap.png)

- **Where:** Web, any shortcut. On the real engine, second taps after 150, 350 and 600 ms all ended in silence.
- **What goes wrong:** an excited parent taps Home goal twice. The song starts and fades out at once, just as the team celebrates.
- **Suggestion:** ignore a second tap on the same shortcut for about a second after it started. Stop music and Stop now still work at once.

### C2. Load on a game type seems to do nothing
![Before the tap, 3 s after it, and the same on a tablet](c2-load-nothing.png)

- **Where:** Web at 390 px, Setup › Game type. The card that asks "Load this game type?" opens at the top of the page, 1,262 px above what is shown.
- **What goes wrong:** they tap Load, see no change, and tap again or give up. The game keeps the old shortcuts.
- **Suggestion:** scroll to the card, or open it over the page. The card itself is good: it says what goes away and which songs are missing.

### C3. Planning's covers lie on top of Media
![Phone and tablet](c3-covers-through.png)

- **Where:** Web, Planning, then Media, at both widths.
- **What goes wrong:** song names in the list are hidden under covers that do not belong to them. It looks broken, and the wrong song is easily added.
- **Suggestion:** put the Media panel above Planning's covers.

### C4. The light look has too little contrast, the game clock too
![In-game and Network in the light look](c4-light-contrast.png)

- **Where:** Web in Solarized light, which Setup recommends for bright light. WCAG 2.2 AA asks for 4.5:1, or 3:1 for large text.

| Text | Contrast |
|---|---|
| The chosen page in the menu, and the chosen tab in Setup | 2.66:1 |
| "Nothing cued" on a shortcut | 2.69:1 |
| Arena sound: Online | 2.82:1 |
| The game clock | 2.84:1 |
| White on the green buttons (Next, Save) | 2.93:1 |
| Explanations in Setup | 3.64 to 4.08:1 |
| Song names on the shortcuts | 4.08:1 |

- **What goes wrong:** in a bright arena the clock, the song names and the page you are on are the hardest things to read.
- **Suggestion:** darken the green and the grey. Desktop's light look already does: the texts I sampled there have 5.8:1 or more, except the Game sheet's foot (see P4).

### C5. The check says the songs are in order with six of seven shortcuts empty
![One song on seven shortcuts, and the check](c5-check.png)

- **Where:** "Before the game". On the real engine, with one song on Home goal and nothing on the other six, Songs is under "In order": "1 låtar på 1 genvägar, alla finns". Sound was the only thing left to look at, as my engine ran without it.
- **What goes wrong:** they trust the check, and the penalty shortcut is silent when it is needed.
- **Suggestion:** name the empty shortcuts that show in In-game: "6 shortcuts have no song: Away goal, Penalty …".

### C6. The icons lie on the shortcuts' names
![Desktop, In-game with the Game sheet open](c6-desktop-icons.png)

- **Where:** Desktop at 1440 × 900, 16 shortcuts, Game sheet open. The icon covers the top of the first letters.
- **What goes wrong:** names are slow to read at a glance.
- **Suggestion:** on low shortcuts, put the icon beside the name, as Web does on a tablet.

### C7. Paired devices has no background
![Dark and light](c7-devices.png)

- **Where:** Web at 820 px, ⋯ › Paired devices. The title and the note lie straight on the dimmed page. In the light look the title has 1.43:1 and the note 2.04:1.
- **What goes wrong:** the admin cannot read when a device is forgotten, or find the button that closes the list.
- **Suggestion:** give it the same card as "Pair another device" and the guide.

### C8. The connection dot covers the away team's name
![By hand, and when OVR does not answer](c8-header.png)

- **Where:** Web at 390 px, whenever the middle of the header is wide: a score kept by hand in Swedish ("BORTA"), or "Inget svar från OVR".
- **What goes wrong:** the team's name and the dot that says whether the phone is connected are both hard to read, just when OVR has failed.
- **Suggestion:** give the dot its own room, and shorten the source on a phone ("OVR ?").

### C9. Next period acts at one tap and has no way back
![Before, and after one tap](c9-period.png)

- **Where:** Web, tap the score. Next period changes at once; when OVR's clock was showing, it also went to 0:00. There is no button for the period before.
- **What goes wrong:** tapped by mistake in period 2, every device shows period 3. By hand, I found no way back except New game, which also clears the score.
- **Suggestion:** − and + for the period, as for the score, or an Undo for some seconds.

### C10. The three transition buttons have no words
![Web and Desktop](c10-symbols.png)

- **Where:** Web and Desktop, beside Speaker. The names (Cut, Crossfade, On the beat) are only in tooltips, which a phone does not show.
- **What goes wrong:** a parent cannot tell what they do. One of them is large, white and looks switched on. Trying them changes how the next song starts, on every device.
- **Suggestion:** a word under each symbol. Consider leaving them out on a phone until somebody turns them on.

### C11. English in the Swedish app
![Game types, the guide after a wrong password, and the shortcuts](c11-english.png)

- **Where:**
  - Game types: Hockey, Normal match and F10 poolspel have English descriptions, next to Wrestling, Handboll and Basket in Swedish.
  - The shortcuts themselves: Home goal, Penalty, Break music, Warm-up, Team change.
  - The groups Music and Effects in Planning.
  - After a wrong Wi-Fi password: "The kit could not join Norrvik Arena, and makes its own network again." The box's own script has the same English text. "The kit" is a name the admin has not seen before.
- **What goes wrong:** the error is the worst, as it comes when the admin is already stuck. It does not say that the password may be wrong either.
- **Suggestion:** translate them, and say "Kontrollera lösenordet". A Swedish game type should give Swedish shortcuts.

### C12. Half of Setup's pages are out of sight
![Setup as it opens, and scrolled](c12-tabs.png)

- **Where:** Web at 390 px. The row of pages ends neatly after "Matchtid och matchdata", with no sign that it goes on. Sound, Network and OV DJ Engine (with Health) are to the right.
- **What goes wrong:** the admin looks for Network or Output level, does not find it, and concludes that it is only in Desktop.
- **Suggestion:** on a phone, a list of the pages. Or let the last one be cut and fade out.

### C13. Output level jumps to the loudest without asking, except from Headphones
![The question, which only comes from Headphones](c13-level.png)

- **Where:** Web and Desktop, Setup › Sound. Line (−10) to Line (+4) was sent at once in both. So was Mic (−40) to Line (−10).
- **What goes wrong:** one slip in the list during a game and the arena is suddenly much louder. When it does ask, the list already shows the new level, so it looks done before anybody has answered.
- **Suggestion:** ask for every step up while music plays. Keep the old level in the list until the answer is yes. Explain by what is plugged in, not only by "+4".

### C14. A notice covers Stop music and part of Stop now
![The notice over the buttons](c14-toast.png)

- **Where:** Web at 390 px. "Home goal: ingen låt på tur" covers all of Stop music and 25 of Stop now's 110 px. A tap does go through.
- **What goes wrong:** they want to stop the music and look for the button under the notice.
- **Suggestion:** put notices above the row with the stop buttons.

### C15. The address in the guide cannot be read
![Dark blue on dark](c15-guide-link.png)

- **Where:** Web, first-start guide, the venue's Wi-Fi, when the page was opened by its number and not by `ovdj.local`. The link is the browser's own blue, 1.80:1, and 18 px high.
- **What goes wrong:** the one thing the admin must open is the one thing they cannot see. Join is grey, and the message comes at the last step.
- **Suggestion:** the app's own link colour, as a button. Say it at the first step.

### C16. "Sound output lost" does not say what to do
![Desktop](c16-sound-lost.png)

- **Where:** Web and Desktop. The banner names the sound card and the fault. In Desktop it lies over the title of the check's card, which says "Något är tyst".
- **What goes wrong:** the arena is silent, and a volunteer reads the name of a sound card.
- **Suggestion:** "No sound in the arena. Check the cable to …", with the check one tap away. Show one message, not two over each other.

### C17. The same thing has different names in Web and Desktop
See the table below. Web's PIN page even sends people to Desktop's "Para ihop en enhet till" in the same sentence as its own "Parkoppla en enhet till".

- **What goes wrong:** somebody who learned one app, or helps by phone, looks for a word that is not there.
- **Suggestion:** one list of words for both.

## Web and Desktop side by side

| | Web | Desktop |
|---|---|---|
| Play, Speaker, transitions, Pause, Stop music, Stop now | the same | the same |
| Health, Output level, Network | the same content | the same content |
| Where songs are put on shortcuts | Planning (Planering) | Set list (Låtlista) |
| A button for a moment of the game | shortcut (genväg) | shortcut in In-game, lane (spår) in the Set list and Media |
| Game types | Setup › Game type, "Ladda …" | Sessions, "Börja från den" |
| New game | Setup › Game | Set list, bottom right |
| Teams, game format | Setup › Game | Sessions |
| Pairing | "Parkoppla en enhet till", step by step | "Para ihop en enhet till", both codes at once |
| The sound works | "På" | "Igång" |
| The light look | "Solarized ljus", in Skärm | Light, in Utseende |
| The score | at the top | on the edge of the Game sheet, at the bottom |
| First-start guide | three steps | one page |

## Polish

- **P1.** Desktop, Set list: the switches for playing on, shuffle and repeat are 20 × 18 px. WCAG 2.2 AA asks for 24 × 24. Web's are large. [Picture](p-desktop-switches.png)
- **P2.** Web, score panel: "Klart" and "Sköt den för hand" are 32 px high, and the lines in the Game sheet 38 px. This is above WCAG's minimum, and small for a hand in a hurry.
- **P3.** Web on a phone: the Game sheet's buttons for its size run off the right edge.
- **P4.** The Game sheet's small text on khaki is 3.1 to 3.7:1, in both looks, and in Desktop.
- **P5.** Web: an empty band stays where the stop buttons come, and on a phone it costs a row of shortcuts.
- **P6.** Losing Engine: the screen says it shows what it last knew, but not whether the music goes on. [Picture](c17-offline.png)
- **P7.** Pairing by PIN: the name is required and its example looks filled in. By QR code the device gets a name by itself; do the same here. The line with `sudo ovdj-kit pin` is not for a parent. [Picture](step-1-pin.png)
- **P8.** A device paired by QR code gets a name such as "Linux 2". Two of the same kind cannot be told apart in Paired devices; offer to name it.
- **P9.** "1 låtar på 1 genvägar" should be "1 låt på 1 genväg".
- **P10.** The check says "1 of 46 songs is not found" in Web without saying which song, and has no way to it.
- **P11.** "Stoppa musiken" fades and "Stoppa nu" is silent at once. The words do not say so, though the red colour helps.

## The tasks, step by step

**1. The volunteer parent: done, without help.** The codes are numbered, the phone says who was let in, and the goal song was one tap. Trouble: C1, C10, P7.
![Pairing by QR code, Home goal, Stop music](step-1-parent.png)
![Pairing by PIN](step-1-pin.png)

**2. The DJ in a game: done.** Speaker turns red and says how to bring the music back. The covered break music keeps a dashed edge. The bar with the stop buttons is on every page. Trouble: B2, C6, C8, C9, C14.
![Phone](step-2-phone.png)
![Tablet](step-2-tablet.png)
![Desktop](step-2-desktop.png)

**3. The party host: not as written.** There is no Party game type in Web or Desktop, so the host must choose between sports. I used F10 poolspel. Filling a lane, shuffle and repeat then worked well, and Web says in words what each switch does. Trouble: C2, C3, C11, P1. If Party is already planned, fold this into it.
![Web](step-3-web.png)
![Desktop](step-3-desktop.png)

**4. The club's admin: done.** The guide is short, a wrong password leads back to the same step, and Health begins with one plain sentence. Trouble: C7, C11, C12, C13, C15.
![Web](step-4-web.png)
![Desktop](step-4-desktop.png)

## What was tried, and what was not

- Web ran headless at 390 × 844 and 820 × 1180 against the fake engine. C1, C5, the view-only phone and the score by hand were also tried on the real engine, with its demo songs and no sound.
- Desktop ran offscreen at 1440 × 900, mostly against the fake engine. The tour, the check and the order of a goal and a penalty were also tried on the real one.
- Each task was done in Swedish and English, and in dark and light, but not every page in all four combinations.
- Contrast in Web was worked out from the colours of each text. In Desktop it was sampled from the pictures, for a few texts only.
- Not tried: real phones, tablets or a box, a phone's camera on the QR codes, sound, screen readers, Spotify.
- In the fake engine a shortcut runs out of songs. The real one starts over with the Hockey type, so "ingen låt på tur" in some pictures is not a finding.
