# 0017: Spotify plays on a box, and the login belongs to the device that made it

- **Status:** accepted
- **Date:** 2026-12-31
- **Related issues:** #733, #511, #588, #665, #667

## Context

A box has all that Spotify needs to play, but there was no way to log in: nothing on it could be given the Client ID, and its guide says that Spotify
does not play there. A box is also not like a laptop. It has no user of its own, it is lent and shared, and a login left on it is somebody's account
in the hands of the next one.

The other choice was a box without Spotify in 1.0, with Chromium taken out of its image.

## Decision

Spotify is allowed on a box, with these safeguards:

- **Setup › Spotify has a field for the Client ID**, in both apps. It is no secret, and stays when a login goes. Another ID logs out whoever is in.
- **A login is forgotten at a restart.** It is then never written to the card.
- **Every device shows whose account it is**, in Setup and beside each Spotify song.
- **Any device with full access can log out**, not only the one that logged in.
- **After 6 hours without a Spotify song** it is logged out.
- **The login is tied to the device that made it.** When that device has been away for 4 hours it is logged out, though never in the middle of a Spotify
  song. When that device is forgotten it is logged out at once, also when a device is paired again under the same name.
- **"Keep me logged in on this box"** switches off all three: the restart, the 6 hours and the 4 hours. Only that device can choose it. A kept login goes
  by Log out, when its device is forgotten, or when the box is emptied.
- **A kept login is on the card encrypted**, with a key made from the token of the device that logged in. The box has only a hash of that token, so whoever
  takes the card cannot read the login.

Only a box has the restart, the hours, the encryption and the tie. On a computer a login works as before; the Client ID field and the account's name
are there too.

### What this changes in earlier decisions

- **[0013](0013-spotify-is-not-for-games.md) holds as it is**, on a box too: Spotify is for private listening, not for games, and the same sentence says
  so. New is that a box, which mostly stands at a venue, has Spotify all the same. As 0013 says, OV DJ cannot know where it is, and does not lock it.
- **[0010](0010-browsers-for-spotify.md) holds for which browser plays.** It has Widevine fetched "onto the user's own computer, after a yes in Setup".
  That computer may now be a box, and the yes comes from a device with full access. Widevine is still in no package and no image. New is that logging out
  on a box also deletes what Spotify left in the box's own browser.

## Consequences

- After a restart, a kept login is back only when its device has connected again.
- Each person needs a Client ID of their own, or a place among the few people that its owner may add at Spotify.
- On a phone the login has one step more: an address is copied and pasted, as Spotify does not send a browser back to `http://ovdj.local`.
- Spotify's own page still lists the app as allowed after a log out. It is taken away there.
- Whoever loses the device that logged in has to have it forgotten, or press Log out on another one.
- Where OV DJ goes with Spotify after 1.0 is not decided here.
- **As of 2026-12-31:** decided, and not built.

## Where it is in the code

To come with #733: `spotify/src/` and `ovcp/src/pair.rs`, the page Setup › Spotify in both apps, and
[requirements/03-sp-spotify.md](../../requirements/03-sp-spotify.md). The proposal on #733 has the OVCP words.
