# Risk assessment: OV DJ box v1

**Draft, 2026-12-29.** Made from the build sheet and the software, without a finished box. The levels are a first proposal. **Person:** somebody who knows
electronics and product safety goes through it, and the manufacturer accepts what is left.

**How bad:** 1 a nuisance, 2 a small injury or damage, 3 a serious injury or a fire. **How likely**, with what is done: A hardly, B possible, C likely.
A 3 is never accepted without a test or an expert's yes.

## Electrical

| | What can happen | What is done | Left | State |
|---|---|---|---|---|
| E1 | Shock from the mains | No mains in the box. The power supply is a bought one with its own CE declaration | 3A | Supports. **Person:** the box is only sold with that supply |
| E2 | Short circuit inside, so that wires or boards get hot | Fused input on the HAT. Two wires for each pole. An insulating liner over the steel plate. Insulated joints | 3B | **Person:** the fuse's type and value are in the HAT's specification, which is not in the repository. **The wires and the rocker before the HAT are protected only by the power supply.** **Test:** single faults |
| E3 | The scoreboard gives a higher voltage than the input is set for (5, 12 or 24 V, by a jumper inside) | Optocoupler. Measured before connecting; the guide says so | 2B | **Person:** what happens at 24 V on the 5 V setting. A venue's staff cannot move the jumper |
| E4 | Another plug that fits: a phone line in SCORE (RJ12), powered Ethernet (PoE) in LAN | Marked SCORE and LAN | 2B | **Person and test:** a phone line rings with a high voltage. Tell in the guide, or protect the input |
| E5 | The stored power in the two supercapacitors: too high a voltage over one of them, a leak | 2 × 2.7 V in series is 5.4 V, against 5.1 V from the supply | 2B | **Person:** the margin is small. Check that the voltage is shared evenly, at the supply's highest voltage and in heat |
| E6 | Too much current from the front USB socket | The Pi limits its USB ports | 1A | **Test** |
| E7 | Hum, or current through the sound cable from a mixer on another circuit | None in the box | 1B | **Test:** G14 step 9 |

## Heat and fire

| | What can happen | What is done | Left | State |
|---|---|---|---|---|
| H1 | The fan stops, or the vents are covered: the Pi gets hot | The Pi slows itself down when hot. Vents and a fan. The guide says to keep them free | 2B | **Test:** an hour with the fan stopped, and one with the vents covered. The software for the HAT's fan is missing (#670) |
| H2 | The case softens (PETG at about 80 °C) | An hour in an early case reached 52 °C in the processor, with the holes open | 2A | **Test:** G14 steps 7 and 8, with the finished box |
| H3 | Something inside burns and the case feeds it | Low voltage, 15 W supply | 3B | **Person and test:** the case's material has no known class for burning. The lab says if this power needs a fire-resistant case |
| H4 | A hot surface burns somebody | Limit in G14: the lid below 45 °C | 2A | **Test** |

## Mechanical

| | What can happen | What is done | Left | State |
|---|---|---|---|---|
| M1 | The box is pulled down by its cables and hits a foot | Steel plate as weight, rubber feet | 2B | **Test:** G14 step 4. Weigh it. The guide: not on an edge above people |
| M2 | Sharp edges, on the steel plate or on the print | The plate is inside, coated. Rounded edges outside | 1A | **Test:** feel over a finished box |
| M3 | A finger in the fan | Under the lid, 40 mm, low power | 1A | **Test:** the openings, with the lab's finger probe |
| M4 | The antenna in an eye, when somebody bends down behind the box | It tilts | 2A | The guide |
| M5 | A child swallows the CR1220 cell. This can kill | Behind four screws and under the HAT | 3A | **Person:** the warning on the box and in the guide. That it is hard to reach goes against the rule that the user can replace it from 18 February 2027. **To be solved in the design** |
| M6 | Loose small parts and bags in the carton | | 1A | **Person** |

## Radio

| | What can happen | What is done | Left | State |
|---|---|---|---|---|
| R1 | The box disturbs others, or uses channels that are not allowed | The country is set at the first start, SE if nothing is said. Own network on 2.4 GHz only | 2B | **Test:** power and spectrum with the chosen adapter, antenna and settings |
| R2 | Another antenna gives more power than was tested | One antenna comes with the box; the guide says to use no other. The socket takes any | 2B | **Person.** The Pi's own Wi-Fi without a socket would end this risk |
| R3 | The box is disturbed: the music stops, or starts by itself | The scoreboard input counts a bounce once. No song starts by itself because the arena's clock stops ([decision 0009](../docs/decisions/0009-no-music-when-the-arena-clock-stops.md)) | 1B | **Test:** immunity, with music playing |
| R4 | Radio waves near a person | Low power | 1A | **Test or calculation.** A distance of 20 cm is proposed |
| R5 | The carbon fibre and the steel change the radio and its range | No steel under the Pi's own antenna | 1C | **Test:** G14 step 15 |

## Sound

| | What can happen | What is done | Left | State |
|---|---|---|---|---|
| S1 | A sudden loud sound hurts somebody's hearing | The box gives line level only. How loud it gets is set at the mixer. The guide: turn up from zero | 2B | **Person** |
| S2 | Music covers an alarm or a message about danger | The box is not for that. The guide: whoever runs it must be able to stop it, and the venue's alarm must not go through it | 3A | **Person** |

## Cybersecurity

What the software does is in [cybersecurity.md](cybersecurity.md). In short:

| | What can happen | What is done | Left | State |
|---|---|---|---|---|
| C1 | Somebody in the hall takes over the music | Every device pairs with a PIN, on every network, and what is sent on a network that is not the box's own is encrypted | 2B | **Test:** an iPhone on a venue's network (#664) |
| C2 | A false update | Signed updates; the release key is kept offline | 2A | Supports |
| C3 | A known hole is used | Updates. Known holes are looked for before each release, and every night after it | 2B | Supports. **Person:** somebody has to act on what is found, and tell the venues |
| C4 | The box is used to attack others | The firewall lets in four services. Nothing is passed on between its networks, by the firewall and by a rule of the box's own. Another such rule lets the box open no connection to other devices on its networks, so that whoever takes over OV DJ Engine reaches no router, NAS or camera from there (#918); root could take it away. No password from the factory | 2B | Supports. Tested every night (#669, #918) |
| C5 | Names, logins and passwords get out with a lost, sold or lent box | The card is behind the front. Of a device's token only a hash is kept, and no Wi-Fi password on the part of the card that any computer reads once a device has paired | 2B | **Gap:** #666 |

## Power loss

| | What can happen | What is done | Left | State |
|---|---|---|---|---|
| P1 | The power goes, and the box does not start again | The system is read-only, and an update is laid beside the one that runs. The engine's files are written beside the old ones and renamed. Tried with cuts on a virtual computer | 1B | Supports. **Test:** G14 step 18 on a real card |
| P2 | The same, helped by the HAT's stored power (2 to 3 s) | The HAT tells the Pi | 1B | **Gap:** no software listens: #670 |
| P3 | The music starts by itself when the power comes back | After a start nothing plays until somebody presses (RP-33) | 1A | Supports |

## What came out of it

These need an answer before the parts list is frozen: **E2** the fuse and the wires before it, **E3** and **E4** what the scoreboard input survives, **E5** the supercapacitors, **H3** the case's
material, **M5** the coin cell.
