# Technical file: OV DJ box v1

**Draft, 2026-12-29.** What the marks mean is in [README.md](README.md). The order follows RED Annex V.

## The product

| | |
|---|---|
| Name | OV DJ box |
| Type | To be decided, for example `OVDJ-BOX-1`. **Person** |
| What it is | A small computer that plays music through a venue's sound system. It is run from a phone, tablet or computer on the same network |
| Used by | Staff and volunteers of a sports club or venue, after reading the user guide |
| Used where | Indoors, dry, on a table or shelf beside the mixer. A rink's booth is cold and can be damp: the limits are to be tested. **Test** |
| Not for | Outdoors; children; alarms, evacuation messages or anything that safety depends on; loudspeakers straight on the output (it has line level only) |
| Size | 175 × 126 × 43 mm, by the CAD model, without feet, antenna and connectors |
| Weight | To be weighed. **Test** |
| Power | 5 V DC, at most 3 A, from the power supply that comes with it |
| Pictures | Outside, the marking and the inside of a finished box: none yet. **Person** |

### What it connects to

| | Where | What |
|---|---|---|
| 5V | Back | USB-C, power in only |
| POWER | Back | Rocker switch that cuts the 5 V |
| L, R | Back | Line output, two RCA jacks |
| LAN | Back | Network cable, RJ45 |
| SCORE | Back | Input from the scoreboard, RJ12, through an optocoupler |
| ANT | Back | Wi-Fi antenna, RP-SMA |
| USB | Front | USB-A, for a stick with music or an update |
| Button | Front | Shuts down in order; starts again |
| Display | Front | 3.12" OLED |

The Pi's own HDMI, sound and power sockets are inside the case and not used.

## Block diagram

Drawn from the build sheet of 2026-12-29. **Person:** the HAT's part is to be checked against its schematic.

```mermaid
flowchart LR
  mains([Mains]) --> psu[Power supply<br/>5.1 V 3 A]
  psu -->|USB-C, 5 V| rocker[Rocker switch]
  subgraph box [OV DJ box]
    rocker -->|5 V| hat[OV DJ HAT<br/>fused input, stored power,<br/>clock with CR1220]
    hat -->|5 V, sound I2S, GPIO| pi[Raspberry Pi 4<br/>microSD: system and data]
    hat -->|line level| rca[RCA board]
    hat -->|SPI, 3.3 V| oled[OLED display]
    hat --- button[Front button<br/>with light ring]
    hat -->|5 V, speed| fan[Fan]
    opto[Optocoupler<br/>on the HAT] --> hat
    pi --- wifi[USB Wi-Fi adapter<br/>may be dropped]
    pi --- lansock[LAN socket]
    pi --- usbsock[Front USB socket]
  end
  rca -->|L and R| mixer([Mixer or amplifier])
  score([Scoreboard<br/>5, 12 or 24 V]) --> opto
  wifi --- ant([Antenna])
  lansock --- net([Venue's network])
  usbsock --- stick([USB stick])
```

How the parts of the software fit together is in [the architecture](../docs/architecture/README.md).

## Drawings and specifications

| What | Where | State |
|---|---|---|
| Case, assembly and build steps | The owner's CAD project "OV DJ box" (3D Builds) | Outside the repository. **Person:** export STEP, drawings and the build steps to `compliance/drawings/` |
| Face panel: `ovdj-front-panel-edge-cuts.dxf`, `ovdj-front-panel-silkscreen.dxf` | Named in the build sheet | Not in the repository. **Person** |
| HAT: `ovdj-hat-spec.md`, `ovdj-hat-edge-cuts.dxf`, schematic, layout, its own parts list | Named in the build sheet | Not in the repository. **Person.** The specification is needed for the fuse, the stored power and the scoreboard input |
| RCA board: `ovdj-rca-board-edge-cuts.dxf` | Named in the build sheet | Not in the repository. **Person** |
| Steel plate: `ballast-plate.dxf` | Named in the build sheet | Not in the repository. **Person** |
| Carton and insert | The owner's CAD project "OV DJ packaging" | Outside the repository. **Person** |
| Which pin does what | [The kit's guide](../packaging/kit/GUIDE.md) | Here, but for the design without the HAT |

## Parts

From the owner's parts list. **It is not frozen.** "Read" means that the declaration itself was opened on 2026-12-29. A declaration for a part is about that part as its maker
sells it: it supports the box's own assessment and does not replace it.

### Parts that matter most

| Part | Chosen | Supplier's declaration | State |
|---|---|---|---|
| Computer | Raspberry Pi 4 Model B, 4 GB | [EU declaration](https://pip-assets.raspberrypi.com/categories/547-approvals/documents/RP-001022-CF-3-rpi-4b%20EU%20Declaration%20of%20Conformity%20(DoC).pdf) of 17 July 2025: RED and RoHS, with EN 300 328 V2.2.2, EN 301 893 V2.1.1, EN 301 489-1 and -17, EN 62368-1, EN 62311, EN 18031-1 | Read. **It names EN 18031-1 but not EN 18031-2** |
| Power supply | Raspberry Pi 15 W USB-C, KSA-15E-051300HE | [EU declaration](https://pip.raspberrypi.com/categories/503-approvals/documents/RP-001008-CF/EU.pdf) of 27 June 2024: RoHS, EMC, low voltage, ecodesign | Read. It cites EN 55024 for immunity: ask for a newer one |
| Wi-Fi adapter | USB, MT7612U with RP-SMA; no model chosen | None found | **Person.** Needs an exact model with a declaration for RED, or it goes |
| Antenna and pigtail | 2.4/5 GHz dipole, RP-SMA, about 110 mm; not chosen | None | **Person.** It has to be one that the adapter was assessed with |
| HAT | Own design | None: it is ours, and is tested as a part of the box | **Test** |
| Display | 3.12" OLED, SSD1322; no maker chosen | None found for the module in the build sheet. Its RoHS papers have to be asked for | **Person** |
| Fan | Noctua NF-A4x10 5V | [Noctua's certificates](https://www.noctua.at/en/coc) (CE and EMC, RoHS, REACH). The page is known; the papers were not opened | **Person:** file them |
| Case | PETG with carbon fibre, 3D-printed | None | **Person:** the filament's data sheet, with its class for burning (UL 94) |
| Coin cell | CR1220 | None | **Person:** maker, safety data sheet, marking |
| Supercapacitors | 2 × 10 F, 2.7 V, in series on the HAT | None | **Person:** data sheet; the balance between the two |

### The rest

They need the supplier's RoHS statement (**Person**), and little else.

- Keystone couplers for LAN (Cat6), front USB (USB-A) and SCORE (RJ12), and the leads to them
- RCA board with two jacks, face panel (FR4), USB-C socket board with 5.1 kΩ resistors
- Rocker switch (12 V DC type, used at 5 V), front button 19 mm with a 3 to 5 V light ring
- JST plugs and sockets, wire of 0.25, 0.34 and 0.5 mm², spade connectors, heat-shrink
- microSD card, 32 GB
- Steel plate 3 mm with a liner of plain PETG, brass inserts, screws, spacers, rubber feet, foam tape

## Software

| | How it is told apart |
|---|---|
| The box's system | One image: Fedora IoT with OV DJ in it. Its version is in `/usr/share/ovdj/kit/version`, and OV DJ Desktop shows it under Setup › OV DJ Engine |
| OV DJ Engine, OV DJ Desktop | The package's version (`packaging/ovdj.spec`) |
| What a version was built from | The git tag of the release. See [Making a release](../docs/release.md) |
| Firmware | The Pi's comes from Fedora's packages in the image. The HAT has none, but an identity chip |

As of 2026-12-29 the version is 0.1.0 and nothing is released. **The version that a sold box has is written here before the declaration is signed.** Each release has a list
of the parts of its software (SBOM), `ovdj-engine-….cdx.json` and `ovdj-kit-….cdx.json`.

What affects the requirements: the Wi-Fi's country, bands and mode (`packaging/kit/ovdj-kit`), pairing, the firewall, the updates, and the fan and power loss (#670).

### Updates and support

**Updates today** ([decision 0011](../docs/decisions/0011-releases-are-signed-by-hand.md), RP-195 to RP-198, RP-203 to RP-205):
- An update is one signed file, sent from OV DJ Desktop or put in with a USB stick. The box refuses one that is not signed with OV DJ's key, or with one that its owner has added ([0020](../docs/decisions/0020-a-box-takes-its-owners-key.md)), is damaged, or is older.
- It waits until nothing plays and no game is on. If OV DJ Engine does not answer afterwards, the box goes back to the version before.
- Nothing is installed without a person who sends it or puts in the stick. **The box does not look for updates by itself**, so its owner has to be told in another way.

**Proposed policy. Person: the owner decides.**
- Security updates are free, for the whole support period, and are not held back for new features.
- The support period is at least five years from the last box sold, with its end date in the guide and where the box is sold.
- Fedora supports each of its versions for about 13 months, so the box's system has to be moved to a new Fedora about once a year for as long as that.

## Standards

What the lab and the qualified person are asked about. **None of it has been tested on the box.** The versions are those in the Official Journal's list for RED as read on
2026-12-29; it is looked at again before the declaration.

| For | Standard | Note |
|---|---|---|
| Safety, Article 3(1)(a) | EN IEC 62368-1 | Not found in RED's list. The manufacturer may still assess with it |
| Health, 3(1)(a) | EN IEC 62311 or EN 50665 | As above. The distance to a person goes in the guide |
| EMC, 3(1)(b) | EN 301 489-1, EN 301 489-17 V3.3.1; EN 55032, EN 55035 | -17 is listed with limits |
| Radio 2.4 GHz, 3(2) | EN 300 328 V2.2.2 | Listed |
| Radio 5 GHz, 3(2) | EN 301 893 V2.2.1 | Listed. The older V2.1.1, which the Pi 4 is declared to, [leaves the list on 15 May 2028](http://data.europa.eu/eli/dec_impl/2025/893/oj) |
| Security, 3(3)(d) and (e) | EN 18031-1:2024, EN 18031-2:2024 | Listed with limits. See [cybersecurity.md](cybersecurity.md) |
| RoHS | EN IEC 63000:2018 | |

**Radio use (Article 10(2)):** the box's own network is in the 2.4 GHz band only. On a venue's network it may use 5 GHz too, where 5150 to 5350 MHz is for indoor use only. The country is set at
the first start, SE if nothing else is said. **Person:** whether the carton needs the sign for restrictions (Article 10(10)).

## Test reports

None yet. Four early measurements, none of them with the box as it is described here:

| Date | What | Result |
|---|---|---|
| 2026-12-29 | Heat, one hour under light load: Pi 4 in a printed case (PLA with carbon fibre), PoE HAT's fan, the holes for connectors open (#532) | At most 52 °C in the processor, no warning of low voltage. The finished box will be warmer |
| 2026-12-29 | Does the box pass traffic between its own Wi-Fi and the cable? The image, with virtual cards ([cybersecurity.md](cybersecurity.md)) | No, as long as the firewall runs (#669) |
| 2026-12-30 | The same, with NetworkManager's real shared network and the rule of the box's own (#669) | No, also with the firewall stopped. Without that rule a computer on the own Wi-Fi reached the cable when the firewall was stopped |
| 2027-01-01 | Does the box reach other devices on its networks? The image, with made-up devices on virtual cards, as the Engine's user and as root, by TCP, UDP and IPv6 (#918) | Before: all of them. Now none, also with the firewall stopped. Names, time, addresses and `ovdj.local` work. The same for TCP in a virtual computer with SELinux on. A real box is not tried |
| 2026-12-30 | Can a phone with WPA2 only, and one with WPA3 only, join the own Wi-Fi? The image in a virtual computer, with radios that Linux makes up (`test-wifi.sh`, #668) | Yes, both, and neither with a wrong password. Bluetooth cannot be started. The Pi's own radio is not tried |
