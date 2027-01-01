# Making a release

Two keys sign what a kit (a Raspberry Pi with the SD card image) is updated with (#490):

| | The release key | The nightly key |
|---|---|---|
| Signs | releases, by hand | the build of every night, in GitHub's CI |
| Where it is | on the owner's own computer, encrypted with a password, with a backup elsewhere; never at GitHub | a GitHub secret, `NIGHTLY_UPDATE_KEY` |
| Who takes it | every kit | only a kit that was set to follow nightly builds |

As of 2026-12-28 neither key is made, and CI does not sign yet.

The kit tells them apart by the key and not by what the file says: something signed with the nightly key is never a release.

## Once: the keys

On the owner's own computer:

    mkdir -m 700 -p ~/.ovdj-keys
    packaging/release.py key ~/.ovdj-keys/ovdj-release.pem
    packaging/release.py nightly-key

The first asks for a password, and keeps the key, encrypted with it, only in that folder. Keep a copy of the file and the password
apart from the computer (a password manager, or an encrypted backup), as a lost key cannot be made again. The second needs `gh` logged in as an admin of the repository, and leaves no copy here.

Commit the public halves they made, `release.pem` and `nightly.pem` in `packaging/kit/image/files/usr/share/ovdj/kit/keys/`, through a
pull request. **A kit takes updates only if its card was made after that.**

- **The release key is lost:** kits can no longer be updated, and each needs a new card. Hence the copy apart from the computer.
- **Somebody else may have the release key:** they could make an update that every kit takes. Make a new key, and new cards.
- **The nightly key** is lost or known to others: delete `nightly.pem`, run `packaging/release.py nightly-key` again and make a release.
  Kits that follow nightly builds take the release, and with it the new key.

## Each release

1. **Number.** Set `Version:` in `packaging/ovdj.spec` to it, such as `1.0.1`, with an entry in `%changelog`. The desk and the engine have their
   own: `project(… VERSION …)` in `clients/qt/CMakeLists.txt` and `version` in `ovcp/Cargo.toml`. Merge that.
2. **Try it** with [the acceptance test](acceptance-test.md).
3. **Tag** the commit on main that was tried:

       git switch main && git pull
       git tag v1.0.1 && git push origin v1.0.1

4. **Build**, on the tag. All the tests are run first, and nothing is built if one fails. It takes about an hour and a half:

       gh workflow run nightly.yml --ref v1.0.1 -f release=true
       gh run list --workflow nightly.yml

   **It stops if a vulnerability is known** in the engine's crates or in the packages of the kit's image, and then makes no card and no update: see
   [A hole that is known](#a-hole-that-is-known).

5. **Fetch** what it made (the number of the run is in the list):

       gh run download RUN -D release

6. **Sign**, on the owner's computer. It looks through the file, compares it with the tag here, and asks:

       packaging/release.py sign --key ~/.ovdj-keys/ovdj-release.pem release/ovdj-kit-update-aarch64/ovdj-kit-1.0.1-aarch64.unsigned

7. **Check**, as a kit does it. It must say `release 1.0.1 for aarch64: whole, and signed with the release key`:

       OVDJ_UPDATE_KEYS=packaging/kit/image/files/usr/share/ovdj/kit/keys \
           packaging/kit/image/files/usr/libexec/ovdj/ovdj-update check release/ovdj-kit-update-aarch64/ovdj-kit-1.0.1-aarch64.ovdj-update

   Update a kit with it from a USB stick too (acceptance test G10).
8. **Publish.** First as a draft; look at it on GitHub, and then publish it there:

       gh release create v1.0.1 --draft --title "OV DJ 1.0.1" --notes "What is new" \
           release/rpms-*/*.rpm release/windows/dist/*.exe \
           release/ovdj-kit-card-aarch64/*.raw.xz release/ovdj-kit-card-aarch64/*-firmware.txt release/ovdj-kit-update-aarch64/*.ovdj-update release/sbom-*/*.cdx.json

   The two `.cdx.json` files list what the release is made of (SBOMs), with the licence of each part. They must be there: the check of every night reads the kit's.
   If more than a day has gone since step 4, look once more first, as below.

9. **Keep the source** of what is in the box's system: see [below](#the-source-of-a-release).

A release's number has two or three parts. A nightly build has the number before it and the day, `1.0.1.20270215`: it is newer than 1.0.1 and
older than 1.0.2, so a kit that followed nightly builds comes back to the releases with the next one.

## The source of a release

Whoever gets a box may ask for the source of all that is in it, for three years after it was sold and for as long as it is supported (GPL-3.0 section 6, GPL-2.0 section 3; [the offer](../packaging/kit/YOUR-OWN.md)).

| Of | Where it is | Kept by |
|---|---|---|
| OV DJ | The tag, and the `.src.rpm` beside the release. Never delete the tag of a release that was sold | GitHub |
| The crates | `Cargo.lock` at the tag, and crates.io | crates.io. To have a copy too: `cargo vendor` at the tag |
| Fedora's packages, about 6 GB for each release | Fedora's build system has them, but has promised us nothing | **Us:** fetch them once for each release that boxes are sold with, and keep them on a disk |
| What starts the Pi: its firmware, and U-Boot | The same. `ovdj-kit-aarch64-firmware.txt` beside the release names them, as `ovdj-firmware.txt` on the card does | The same |

To fetch Fedora's:

    mkdir source-1.0.1 && cd source-1.0.1
    ../packaging/kit/image/parts.py sources ../release/sbom-kit/ovdj-kit-1.0.1-aarch64.cdx.json \
        ../release/ovdj-kit-card-aarch64/ovdj-kit-aarch64-firmware.txt | xargs -n1 curl -fLO --retry 3

## A hole that is known

What OV DJ is made of is compared with public lists (#665):

| | Compared with | When | What is accepted, and why |
|---|---|---|---|
| The crates of `Cargo.lock` | [RustSec](https://rustsec.org), by `cargo deny` | a pull request that changes them, every build, every release | `deny.toml` |
| The packages in the kit's image | Fedora's security updates, by `packaging/kit/image/parts.py` | every build, every release | `packaging/kit/image/accepted.toml` |
| Both, in the newest release | the same | every night, also when nothing is new | the same two files |

What is found in a release that is out becomes an issue by itself. By hand, on Fedora 45 with `cargo-deny`, `python3-rpm` and `gh`:

    packaging/check-released.sh v1.0.1

**It does not see everything:** a hole in a Fedora package that has no update yet, C code that is inside a crate (Lua, Opus), Qt in the installer for Windows, and our own mistakes. For those there
are reports from others ([SECURITY.md](../SECURITY.md)) and the tests in `bench/hardening`.

**When something is found:**

1. **Can it be used against OV DJ?** Read the advisory. If you are not sure, the answer is yes.
2. **Yes, or not sure:** mend it. A crate: `cargo update -p NAME`. A Fedora package: build again, as the image starts from Fedora's newest each time; if it is still
   there the next day, add `dnf -y upgrade NAME` to `packaging/kit/image/Containerfile`. Then make a release.
3. **No:** write why, in the file of the table above, through a pull request. In `accepted.toml` a reason also has a last day.

**When somebody already uses it, or there is a serious incident,** time counts from when we know. For a product that is on the market, the EU's Cyber Resilience Act
([(EU) 2024/2847](http://data.europa.eu/eli/reg/2024/2847/oj), Article 14, since 11 September 2026) asks its manufacturer for:

| Within | What |
|---|---|
| 24 hours | An early warning |
| 72 hours | What it is, which versions, and what a user can do |
| 14 days after there is an update (an incident: one month after the 72 hours' report) | A final report |

They go to [ENISA's Single Reporting Platform](https://www.enisa.europa.eu/topics/product-security/single-reporting-platform-srp), which passes them on. **Before the first box is sold:** the owner reads how it is
reached and has what it takes to log in. Then:

1. Write down when we knew, and how.
2. Send the early warning. It may be short; do not wait for the mending.
3. Tell the venues what to do until there is an update, such as taking the box off a network that others are on.
4. Mend it, make a release, and tell the venues again. The box does not look for updates by itself.

This is not legal advice; whether and when the Act counts for OV DJ is for a qualified person, as in [compliance](../compliance/README.md).
