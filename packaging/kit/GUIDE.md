# The OV DJ kit

A small box that plays the music at a hockey game. You run it from a phone, a tablet or a laptop.

## Play a goal song

1. **Sound:** plug the kit's USB sound card into the loudspeaker or the mixer.
2. **Power:** plug the kit in and wait about a minute.
3. **Wi-Fi:** on your phone, join the network **OV DJ**. The password is on the box's display, or on the label. The phone may say
   that the network has no internet: stay on it.
4. **Phone, tablet or computer:** open **http://ovdj.local**. If it does not open, open **http://10.42.0.1**. It asks for a PIN, once
   for each phone: the display shows it. Without a display, see below.
   The first time, a guide asks for your country, and a name and a password of your own for the Wi-Fi, or the venue's Wi-Fi. Join the new network
   with the phone, and go back to the page. **Skip** does it later: Setup › Network, **Guide**.
5. **Play:** press **Home goal**. Press **Fade out** to end it softly.

The songs on it are samples, made for the kit and free to use anywhere. **Organ** plays an arena organ's next tune at each press. The cheer, the
applause and the two horns are recordings that their makers gave away (CC0): who they are is in `/usr/share/ovdj/kit/CREDITS.md`.

## The box's display and lamp

A box with a display says there what to open on the phone, and, until a phone is connected, the Wi-Fi's password. While a song plays it shows the song, its cover, how long is left, how many devices are
connected, and how loud the left and right sides are. With nothing on, it is darker after 10 minutes, and after 20 only the logo drifts over it: that
spares the display. Any song wakes it, and so does the button.

| Lamp | |
|---|---|
| Blinks | It starts, or updates. Do not switch it off |
| Steady | Ready |
| Two short flashes at a time | It cannot play: the display says why |

## Your own music

Copy your songs to the folder `/home/ovdj/Music` on the kit, in folders of your own if you like. They show in Media within
a few seconds; add them to a shortcut there. MP3, FLAC, WAV, Ogg, Opus and M4A play. Playing music for an audience needs
the licences of your arena.

## Spotify

Spotify is for private listening. Use your own files at games. It needs Spotify Premium and an app of your own at
developer.spotify.com, with the redirect URI `http://127.0.0.1:8898/login`.

1. Open **Setup › Spotify** in OV DJ Web or OV DJ Desktop. If it asks for Widevine, fetch it: that is Google's, and needs the internet.
2. Write the Client ID of your app. This is done once for each box.
3. Press **I understand, log in**, and sign in on Spotify's page. That page then does not load: copy its address and paste it in Setup.

The login is your device's. You are logged out when the box restarts, after 6 hours without a Spotify song, and when your device
has been away for 4 hours. If the box is your own, tick **Keep me logged in here**. Before you lend it: **Log out**.

## The list of what was played

The kit keeps a list of every song it played, for reports to STIM and SAMI. An Admin reads it in OV DJ Desktop, under **Setup › Admin**.

## Who may do what

The first device that pairs with the box is its **Admin**. When an Admin presses **Pair another device** they choose what the new one may do,
and change it later in the list of paired devices:

| | May | Stays |
|---|---|---|
| **Admin** | Everything, also the network, updates, and who is let in | Until forgotten |
| **DJ** | Everything in a game, songs, sessions and shortcuts | Until forgotten |
| **Volunteer** | Play shortcuts, change the score and the clock, and speak | 6 hours, unless an Admin keeps it |
| **Viewer** | Look | 6 hours, unless an Admin keeps it |

The PIN and the code on the box's own display let in a Volunteer, once there is an Admin. A Volunteer stops only what a Volunteer
started. But a shortcut that they press can take the place of the DJ's song, and that one they can stop.

If no Admin is at hand, make one on the box: `sudo ovdj-kit admin NAME`, with the name the device was paired under, and `sudo ovdj-kit admin NAME off`
to make it a DJ. (If the phone is used on the venue's network too, pair it there first.)

## How loud it is

Say what the box is plugged into: **Setup › Sound › Output level**, on a phone or in OV DJ Desktop. Without a device: `sudo ovdj-kit level`, and one of the words below. Finer than that is the
arena mixer's gain, and the faders in OV DJ. The choice stays when the box is switched off or updated.

| Output level | For | A normal song, at the RCA jacks |
|---|---|---|
| Headphones (`headphones`) | Earbuds in the box itself | 0.0125 V |
| Mic (−40) (`mic`) | A mixer with microphone inputs only. **Turn its phantom power (48 V) off**, or use a DI | 0.010 V |
| Line (−10) (`line-10`), until you choose | Most small mixers and amplifiers | 0.316 V, or the card's most |
| Line (+4) (`line+4`) | A professional mixer. The loudest there is | the card's most, about 0.155 V |

The volts are calculated and not measured yet, for a Sound Blaster Play! 3. By them the card reaches neither line level, so both lines are as loud as each other: turn up the mixer's gain.

## Listen before the arena hears it

The headphones are those of the laptop with OV DJ Desktop, over the network; the box has no jack for them. On the laptop, once: **Setup › Sound › Headphones**, switch on
**On this computer**, and choose where the headphones are. Then the headphones button at the top, and **PFL** on a lane, are heard there and not in the arena.

## Start again with who may get in

A password is forgotten, or too many people have one: reset the logins. Nobody has to delete a song for it.

1. Switch the box off. **Hold the button on the front, and switch on.** Keep holding until the display asks **Reset logins?** It is there 5 seconds after the display lights.
2. **Let go now.** If you go on holding, it asks about everything instead.
3. **Hold the button for 5 seconds**, until it says **Resetting …** Changed your mind? Press the button once, or wait a minute: nothing is reset.
4. When it says **Logins are reset**, pair a device. The first one is the Admin. Then choose a new Engine password in OV DJ Desktop: **Setup › OV DJ Engine**.

The Engine password, the users with their passwords, all paired devices and the Spotify login are gone. Songs, shortcuts, sessions, game types, Spotify's Client ID and the networks stay, and OV DJ Desktop
knows the box again. **The Wi-Fi's password and that of `admin` (SSH) are not reset.** Change the Wi-Fi's in **Setup › Network** if somebody has it who should not.

If it says **Not reset**, the logins are as before: switch off, and try again. If it says **Not all reset**, nobody gets in by the old ones, but the Spotify login may be left: do it once more.

Without a display and a button: `sudo ovdj-kit reset-logins`.

## Before somebody else gets the box

Lent out, sold or sent for repair: delete everything that is yours. This is for a box made from the card image, with a display and a button.

1. **To keep the list of what was played,** put a USB stick in the box now. The list is saved on it, and nothing else.
2. Switch the box off. **Hold the button on the front, and switch on.** Keep holding, past **Reset logins?**, until the display asks **Delete it all?** That is 20 seconds after the display lights.
3. Let go. Then **hold the button for 5 seconds**, until it says **Deleting …** Changed your mind? Press the button once, or wait a minute: nothing is deleted.
4. Wait some minutes. Do not switch off the power. When the display says **Ready**, the box is as new, with a new Wi-Fi password.

Your songs, shortcuts, sessions, paired devices, Spotify login, Wi-Fi passwords, the list of what was played, and the user `admin` are gone, and cannot be had back. The version of OV DJ stays.
If it says **Not deleted**, the list did not go on the stick: try another one. If it says **Not all deleted**, write the SD card anew.

Without a display and a button: `sudo ovdj-kit empty`, or write the SD card anew. Passwords and logs are written over before they are deleted, but whoever has the right tools can sometimes find old files on an SD card. If that matters, keep the card and put in a new one.

## When something is wrong

| | |
|---|---|
| No sound, or too low | Is the USB sound card in, and the mixer up? Is the Output level right (above)? `sudo ovdj-kit sound` lists the outputs, and `sudo ovdj-kit sound NAME` picks one. |
| The device asks for a PIN | Every new device does, once. The box's display shows the PIN while the device asks. If a song plays, a device that is in shows it: ⋯ › Pair another device. So does `sudo ovdj-kit pin`. After five wrong ones, wait 5 minutes; after five more, 10, and so on up to an hour. The display and the devices that are in say so. Pull the plug and plug it in again to start over. |
| Somebody has the Wi-Fi's password who should not | Change it: Setup › Network. Forget a device you do not know: `UNPAIR` in OV DJ Desktop's OVCP terminal. |
| Nobody knows the Engine password, or no Admin is left | Reset the logins (above). |
| The page does not open | Is the phone still on the OV DJ network, and not on mobile data? Try http://10.42.0.1. |
| The sound cracks or has gaps | `sudo ovdj-kit load` plays for some minutes and says whether this computer keeps up, and what is wrong when it does not: too much to do, too hot, a weak power supply, or a sound card that comes and goes. |
| Anything else | Pull the plug, wait ten seconds and plug it in again. The shortcuts and songs stay. |

## Its software is free

OV DJ is free software, under the GNU General Public License, version 3, and so is most of the system that it runs on. You may use, change and pass it on.

- **The source of your version:** **Setup › OV DJ Engine** in OV DJ Web has its address. If you cannot get it there, write to <johan@falkenproduktion.se>: we send it for what the sending costs,
  for three years after we sold the box, and for as long as we support it.
- **Your own software on the box,** and where the licences of all its parts are: [Your own software on the box](YOUR-OWN.md).

## Make a kit

| Part | About, in December 2026 |
|---|---|
| Raspberry Pi 4, 2 GB or more | 600–900 kr |
| Its power supply, USB-C, 5 V 3 A | 150 kr |
| A USB sound card, such as Behringer UCA202 or UFO202 | 200 kr |
| A microSD card, 32 GB or more, and a case | look in the shop |

The sound card matters: Fedora does not list the Pi's own headphone jack as supported. HDMI works.

### From the ready card image

There is no ready image to download yet; it is made with `packaging/kit/image` (below).

1. Write the image to the card with Raspberry Pi Imager (**Use custom**) or Fedora Media Writer. Everything on the card is erased.
2. Take the card out and put it in again. Open **ovdj-kit.txt** on it, and write your country, a name for the Wi-Fi and a password.
   Left empty, the kit makes a password. Remember one you choose: the kit wipes it from the card. A password after `admin =` lets you log in to the kit: `ssh admin@ovdj.local`.
3. Put the card in the Pi and plug it in. The first start takes some minutes.
4. For the label: put the card in the computer again, and open **ovdj-label.txt**. A password that the kit made is there until
   the first start after a device has paired; then it is in Setup › Network. If something in ovdj-kit.txt was wrong,
   **ovdj-kit-problem.txt** says what, and the kit made a network called OV DJ instead.

The kit's system is Fedora IoT. A new version is laid beside the one that runs, and if OV DJ does not start in it the
kit goes back to the one before by itself.

**To update it from a USB stick** (a kit made from the card image): copy the update, a file that ends with `.ovdj-update`, to a stick and put it in the
kit. It waits until nothing plays and no game is on, and then starts again by itself; that takes some minutes. If the power goes meanwhile, it
goes on at the next start. After **Not now** on a device it is installed only when somebody presses **Install** there, also with the stick left in. Only updates signed by OV DJ are taken, and by you if you [add a key of your own](YOUR-OWN.md#or-sign-your-own-updates). There are none to download yet.

**Music from a USB stick** (a kit made from the card image): put the stick in the kit. Its songs are in the desk's library while it is in, under `USB` and the
stick's name; with thousands of songs the first time takes some minutes. FAT32, exFAT and NTFS sticks work, and nothing is written to them, but for the list of what was played when you empty the kit. Pull it out,
and what plays from it stops, a warning says so, and its songs are missing until the stick is back. For a game it is safer to have the songs on the kit itself.

**From OV DJ Desktop:** Setup › OV DJ Engine, the panel OV DJ Engine, says when there is a newer version, and sends it.

A kit takes releases only. To try the builds of every night as well, which nobody has tested, write `updates = nightly` in `ovdj-kit.txt` before the
first start, or log in as `admin` later: `sudo ovdj-kit updates nightly`, and `sudo ovdj-kit updates release` to stop. Not for a kit that is used at games.

To make the image, on a Fedora computer with a 64-bit ARM processor, with the two packages in `dist/`:

```
sudo podman build -f packaging/kit/image/Containerfile --build-arg VERSION=1.0 -t ovdj-kit .
sudo packaging/kit/image/make-card.sh localhost/ovdj-kit ovdj-kit.raw
```

### The box with a display

The card image has all of this set. The display is a 3.12" OLED of 256 x 64 dots with an SSD1322; one with 16 pins is set to 4-wire SPI by the jumpers on its
back, as its seller says.

| Part | Pin of the Raspberry Pi 4 |
|---|---|
| Display VCC, GND | 1 (3.3 V), 6 |
| Display SCL (clock), SDA (data) | 23 (GPIO11), 19 (GPIO10) |
| Display CS, DC | 24 (GPIO8), 22 (GPIO25) |
| Display RES | 18 (GPIO24), and 10 kΩ from there to 3.3 V |
| Green lamp, with its resistor | 11 (GPIO17) |
| Button on the front, one that springs back | 5 (GPIO3) and 9 (ground), no resistor |
| Scoreboard's opto board | 13 (GPIO27) |

The resistor on RES keeps the last text on the display when the Pi is off. Without it that text may go out after some seconds.

Do not put `dtoverlay=gpio-shutdown` in `config.txt`: the kit reads the button itself, and that would shut down at the first press, also in a game.
`sudo /usr/libexec/ovdj/ovdj-panel check` says which parts the Pi finds; whether the display works is only seen on it. Connect nothing else to GPIO3: when it goes
to ground the kit shuts down. The USB Wi-Fi (MT7612U) is used instead of the Pi's own whenever it is there.

**The button turns the pages:** press it for a QR code that lets a phone in, press again for how the box is (temperature, Wi-Fi, internet, sound card), and again to go back. It goes back by itself after a minute.
The signs at the bottom right say how the box is connected: a plug for a cable, bars for the venue's Wi-Fi, a mast for its own. A globe is beside the one that the internet goes by, and one that is lost is struck through.

**To switch it off:** hold the button for 3 seconds. The display asks; press once within 4 seconds for yes. It says that it shuts down, and then that you can switch off; now use the power switch. While the kit updates, the button does nothing. When the kit is
shut down and still has power, a press starts it again.

### On a Fedora of your own

1. Write Fedora's 64-bit ARM image to the card, on another Fedora computer:
   `sudo arm-image-installer --image=FEDORA.raw.xz --target=rpi4 --media=/dev/sdX --resizefs`
   (`sdX` is the card: everything on it is erased).
2. Start the Pi with it, make a user and connect the Pi to the internet with a cable.
3. Copy the two packages from the [nightly builds](https://github.com/fa1k3n/ovdj/releases/tag/nightly) and install them:
   `sudo dnf install ./ovdj-engine-*.rpm ./ovdj-kit-*.rpm`
4. `sudo ovdj-kit setup --country SE` (your own country: it decides which Wi-Fi channels are allowed).
5. Write what it shows on a label: the network, the password and the address. `sudo ovdj-kit label` shows it again.

`sudo ovdj-kit setup` can be run again at any time, for instance with `--name` or `--password`. It keeps the songs and the
shortcuts.

**On the venue's network instead:** open OV DJ Web at http://ovdj.local, then Setup › Network › The venue's, and pick the
network. Join it with the phone too, and read the QR code of **Pair another device** on a device that is in, or open **ovdj.local**: others are on that
network, so the phone goes on by itself to an encrypted page at the kit's address there.
The browser warns the first time, because the kit made its certificate itself: choose to see more, and to go on to the page. Then it asks for
the PIN, once for each phone on that network. If an iPhone shows the page but does not connect, use the kit's own network.
The kit opens no connection to other devices on that network, and it reaches the internet by IPv4 only: where there is nothing but IPv6, Spotify and the game sites do not work. The kit makes its own network again if it cannot join, or where that network is not
there. Its own network's name and password are changed on the same page. On the kit itself: `sudo ovdj-kit wifi join "Name of
the network"` and `sudo ovdj-kit wifi own`.
