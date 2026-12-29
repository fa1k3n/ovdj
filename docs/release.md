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

4. **Build**, on the tag. It takes about an hour:

       gh workflow run nightly.yml --ref v1.0.1 -f release=true
       gh run list --workflow nightly.yml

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
           release/ovdj-kit-card-aarch64/*.raw.xz release/ovdj-kit-update-aarch64/*.ovdj-update

A release's number has two or three parts. A nightly build has the number before it and the day, `1.0.1.20270215`: it is newer than 1.0.1 and
older than 1.0.2, so a kit that followed nightly builds comes back to the releases with the next one.
