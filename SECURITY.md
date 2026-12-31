# Security

## Report a vulnerability

Write to **[johan@falkenproduktion.se](mailto:johan@falkenproduktion.se?subject=OV%20DJ%20security)**, with "OV DJ security" in the subject. Swedish or English. **Please do not open a public issue**,
as every venue would be open to it until there is an update.

Say, as far as you can:
- which part: OV DJ Engine, OV DJ Desktop, OV DJ Web, or the box, and its version
- what somebody can do with it, and from where: at the box, on the same network, or from the internet
- how to see it happen

Leave out other people's data, such as names, passwords and logins.

## What you can expect

- An answer from a person within 3 working days, and within 10 whether we see the same thing.
- We tell you when it is mended, and in which version. We aim for 30 days, and less if somebody already uses it.
- When there is an update we publish what was wrong. You are named in it if you want to be.
- Nobody goes after you for looking in good faith: on your own equipment, without reading or destroying what is others', and with time for us to mend it before you tell others.

There is no reward in money.

## What gets security updates

The newest release, and the builds of every night. An older release is mended by updating to the newest.

Known already: OV DJ Engine on a computer of your own, set to let other devices in, does not encrypt what is sent between them, so use a network that
guests are not on. The box does, on every network but its own Wi-Fi ([decision 0016](docs/decisions/0016-encrypted-on-a-venues-network.md)). A
browser warns about the box's certificate, as the box made it itself.

## How we look for holes ourselves

Every release has a list of what it is made of (an SBOM, in CycloneDX): the engine's crates and the packages in the box's system. They are compared with
[RustSec](https://rustsec.org) and Fedora's security updates before a release, and every night for the newest release. How: [docs/release.md](docs/release.md#a-hole-that-is-known).
