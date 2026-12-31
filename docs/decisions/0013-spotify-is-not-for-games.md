# 0013: Spotify is not for games, and no business music service is built in

- **Status:** accepted
- **Date:** 2026-12-28
- **Related issues:** #588, #584, #511
- **Added to by:** [0017](0017-spotify-on-a-box.md), for a box

## Context

Can a venue play Spotify through OV DJ at a game? **No.** Two different permissions are needed, and Spotify gives neither:

1. **From the music service, to use it in public.** Spotify is "only for personal, non-commercial use", and may not be played "publicly from a
   business" ([Spotify][1]). Its terms for apps say the same, and also forbid mixing its songs with other sound and analysing them ([policy][2]).
   Whether a club without profit is a "business" does not matter: a game before an audience is not personal use.
2. **From those who made the music, to perform it.** In Sweden that is Stim (songwriters) and SAMI (artists). Whoever arranges a game needs Stim's
   licence, also for friendly and training matches ([Stim][3]). SAMI: "Yes, all … must pay, non-profit associations too" ([SAMI][4], translated).
   **These licences do not make Spotify allowed**: they are the second permission, not the first.

There are services with the first permission. Soundtrack, which Spotify itself points to, is the best known. It was looked at for OV DJ.

## Decision

- **OV DJ says: "Spotify is for private listening. Use your own files at games."** The same words everywhere it is said, in Swedish: "Spotify är för privat lyssning. Använd dina egna filer på matcher."
- Spotify stays in OV DJ, for listening at home and for finding songs. OV DJ does not lock it at a venue: it cannot know where it is.
- **No business music service is built in, not after 1.0 either.** The reason is Soundtrack's own terms: nothing may be built that puts it together
  "with streams or other content from another service" ([SDK terms][5]), its songs may not be altered, and a player must be approved before it is made
  public. OV DJ's whole idea is one mix of the club's own files, with crossfades, cuts and effects over each other. In Sweden a customer also still needs
  the second permission ([Soundtrack][6]).

## Consequences

- At a game the music is the club's own files, with the arena's or the club's licences from Stim and SAMI.
- A club that has a business music service plays it in its own player, beside OV DJ, on its own input of the arena's mixer.
- The check before a game says the sentence when a lane has songs from Spotify. It stays green: it is information, and nothing is broken.
- New text about Spotify uses the sentence. `clients/ovcp-web/dev/test.mjs` checks it in the apps, the README and here, and acceptance test A32 on ovdj.se.
- Worth looking at again if a service allows its songs in a mix with other sound, in writing.
- **Not looked into:** what each shop allows for a file bought there, and other countries than Sweden.

This is what the terms say, read on 2026-12-28 by somebody who is not a lawyer. It is not legal advice.

[1]: https://support.spotify.com/us/article/spotify-public-commercial-use/
[2]: https://developer.spotify.com/policy
[3]: https://www.stim.se/kund/musik-i-publik-miljo/sport-och-fitness
[4]: https://www.sami.se/sv/om-sami/vanliga-fragor/musik-i-verksamhet
[5]: https://www.soundtrack.io/legal/sdk-terms-of-use/
[6]: https://www.soundtrack.io/licensing/sweden/

## Where it is in the code

`check.spotify.rules` in `clients/ovcp-web/lang/engine.*.json`, `service` in `ovcp/src/check.rs`, and the Spotify page in
`clients/qt/qml/OvcpSettingsView.qml`. Requirement SP-14.
