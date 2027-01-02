# OV DJ box: user guide

> **Draft, not for use.** The words in [brackets] are not decided or not measured. How to run the music is in the [manual](https://ovdj.se/en/manual/).
> **Person:** the final layout, a translation to Swedish (the law takes English or Swedish, but the readers are Swedish clubs), and a test on somebody who has never seen the box.

## Safety

- Use the box only with the power supply that came with it. Do not open the power supply.
- Use the box indoors, in a dry place, between [0] and [35] °C. Keep water, snow and wet gloves away. Has it been in the cold, let it come to room temperature before you switch it on.
- Keep the openings in the lid and underneath free. Do not put anything on the box or cover it. It gets warm in use.
- Stand it flat, where nobody can pull it down by its cables.
- **SCORE is for the scoreboard only.** Never put a telephone line in it. The box is set inside for one voltage, [__] V. Let somebody who knows electricity measure the scoreboard's signal before you connect it.
- LAN is for an ordinary network. Do not feed power over the network cable.
- Use only the antenna that came with the box, and keep it [20] cm from people when the box is on.
- **Sound can hurt.** Turn the mixer down before you connect or start the box, and turn it up slowly.
- **The box is not an alarm.** Whoever runs the music must be able to stop it at once, so that alarms and announcements are heard.
- **Coin cell. Keep it away from children.** Inside the box is a CR1220 cell. Swallowed, it can cause deadly burns in two hours. If you think that somebody has swallowed one, get medical help at once. In Sweden, call 112.
- Do not use a box that is damaged, smells burnt or has been wet. Unplug it, and write to us.

## In the carton

The box · antenna · power supply · quick-start card, with where the source is · the declaration in short.
You need: a stereo RCA cable to your mixer, and a phone, tablet or computer.

## Installation

1. Put the box beside the mixer. Screw on the antenna by hand, and turn it upright.
2. Turn the mixer's channel down. Connect **L** and **R** to a line input on the mixer.
3. If you use the venue's network by cable, connect it to **LAN**.
4. If the scoreboard is to start and stop OV DJ's clock, and its signal has been measured, connect it to **SCORE**.
5. Connect the power supply to **5V**, and to the wall. Switch on **POWER**.
6. Wait until the display says **Ready**, [about a minute and a half].
7. On the phone, join the Wi-Fi that the display shows, with its password. Open the address on the display. The box shows a PIN: type it on the phone, once.
8. Play a song, and turn the mixer up slowly.

**To switch off:** hold the button on the front for 3 seconds, and press it once when the display asks. When the display says that you may, switch off **POWER**.

## Networks and services

The box has these network connections: **Wi-Fi**, its own network or the venue's, and **LAN**. It passes no traffic between them, and opens no connection to other devices on them.
It reaches the internet by IPv4 only: on a network that has nothing but IPv6, Spotify and the game sites do not work.

| Service | For | Who gets in |
|---|---|---|
| Web page, TCP 443 encrypted, and TCP 80 | OV DJ Web on a phone, sound to a desk, updates | Everybody gets the page; it does nothing until the device has given the PIN. On a network that is not the box's own, port 80 only leads to 443 |
| OVCP, TCP 5273 encrypted, and TCP 5270 | OV DJ Desktop | Devices that have given the PIN. TCP 5270 on the box's own Wi-Fi only |
| mDNS, UDP 5353 | The name `ovdj.local` | Everybody on the network |
| DHCP and DNS, UDP 67 and 53, TCP 53 | Addresses to phones, on the box's own Wi-Fi only | Everybody on it |
| SSH, TCP 22 | For whoever looks after the box | Off. On only if somebody chose a password for `admin` before the first start |

**Keep it safe**
- Change the Wi-Fi's password if somebody has it who should not: **Setup › Network**. Choose a long one that is used nowhere else.
- A phone that has been paired is lost? Let the box forget it: `UNPAIR` in OV DJ Desktop's OVCP terminal.
- On a venue's network everything between a phone and the box is encrypted. The browser warns the first time, as the box made its certificate itself: open `https://ovdj.local`, choose to see more, and go on to the page. Do it only when you know that the box is on that network.
- OV DJ Desktop asks if the box has another key than before. Pair again if you have emptied the box, else press **Cancel**.
- Install updates when they come. OV DJ Desktop says so under **Setup › OV DJ Engine**. A USB stick with the update works too. The box takes only updates that we have signed, or that you have, if you gave it a key of your own.
- We make security updates until [date]. After that, do not connect the box to other networks.
- Found a security problem? Write to johan@falkenproduktion.se.

**If a password is forgotten, or somebody has one who should not:** reset the logins. The Engine password, the users, the paired devices and the Spotify login go. Your songs, sessions and networks stay. The Wi-Fi's password is not reset.

1. Switch the box off. Hold the button on the front, and switch on **POWER**. When the display asks **Reset logins?**, let go at once. If you go on holding, it asks about deleting everything.
2. Hold the button for 5 seconds. To stop, press it once instead, or wait a minute.
3. Pair a device. The first one is the Admin. Choose a new Engine password in OV DJ Desktop.

**Before you lend, sell or give away the box,** or send it for repair, delete what is personal on it: songs, sessions, paired devices, Wi-Fi passwords, the Spotify login and the list of what was played.

1. To keep the list of what was played, put a USB stick in the box first. It is saved there.
2. Switch the box off. Hold the button on the front, and switch on **POWER**. Keep holding, past **Reset logins?**, until the display asks **Delete it all?** That is 20 seconds after the display lights.
3. Let go, and then hold the button for 5 seconds. To stop, press it once instead, or wait a minute.
4. Wait some minutes, until the display says **Ready**. The box is as new, with a new Wi-Fi password.

If the display says **Not all deleted**, or if what was on the box is very sensitive, do not pass on its SD card. [How to get a new card: **Person**.]

## Care and the coin cell

Unplug the box, and wipe it with a dry cloth. The cell keeps the clock when the box is off, and lasts [__] years. [How to change it: depends on the design, see the risk assessment, M5.]

## Technical data

| | |
|---|---|
| Model | [OVDJ-BOX-1] |
| Power in | 5 V ⎓ 3 A (USB-C), from the power supply that comes with it |
| Power used | [__] W playing, [__] W switched off with the button, 0 W with POWER off, [__] W the power supply alone |
| Size and weight | 175 × 126 × 43 mm without feet and antenna, [__] kg |
| Sound out | Line level, 2 × RCA, [__] V |
| Scoreboard in | [5, 12 or 24] V DC, at most [__] mA, separated by an optocoupler |
| USB | USB-A for sticks: FAT32, exFAT, NTFS |
| Temperature | [0] to [35] °C in use |

### Radio

The bands and the highest power depend on the radio that is chosen, and are measured on the finished box.

| Band | Used for | Highest power (e.i.r.p.) |
|---|---|---|
| 2400 to 2483.5 MHz | The box's own network, and a venue's | [__] dBm. The Pi 4's own Wi-Fi is given as 20 dBm |
| 5150 to 5350 MHz, **indoors only** | A venue's network | [__] dBm. The Pi 4: 20 dBm |
| 5470 to 5725 MHz | A venue's network | [__] dBm. The Pi 4: 20 dBm |

The Pi's figures are from [Raspberry Pi's label for the Pi 4](https://pip-assets.raspberrypi.com/categories/1043-safety-info/documents/RP-006477-DS-1-Raspberry%20Pi%204%20Model%20B%20E-Label.pdf).

## Free software

The box runs free software, under the GNU General Public License, version 3, and other licences. You may use, change and pass it on. **Setup › OV DJ Engine** in OV DJ Web has the address of the source of
your version, and of how to run your own software on the box. You can also write to johan@falkenproduktion.se: we send the source for what the sending costs, for three years after the sale and for as long as we support the box.

## When it is worn out

**[Crossed-out wheeled bin]** Do not put the box or its power supply in the household waste. Hand them in where electronics are collected, for example at the municipality's
recycling centre. Take out the coin cell first if you can, and put it where batteries are collected. That way poisons are kept out of nature, and metals are used again.

## Who makes it

[Name of the manufacturer]
[Postal address]
[E-mail]

*This text belongs in the guide once it is true, and not before:* "Hereby, [manufacturer] declares that the radio equipment type [OVDJ-BOX-1] is in compliance with Directive 2014/53/EU. The full text of the
EU declaration of conformity is available at the following internet address: [address]."
