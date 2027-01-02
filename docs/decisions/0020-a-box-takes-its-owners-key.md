# 0020: A box takes updates signed with its owner's key, beside ours

- **Status:** accepted
- **Date:** 2027-01-01
- **Related issues:** #991, #490

## Context

OV DJ is GPL-3.0 and the box is sold. Section 6 of the licence asks that whoever buys it can install a changed version and have it run. A box takes only updates signed with OV DJ's keys
([0011](0011-releases-are-signed-by-hand.md)), so until now that took a new SD card, and with it the songs and settings were gone.

To take any update without a signature, after a warning, was also possible. Then a USB stick from a stranger would be one press from running as root.

## Decision

- **A box may have one key of its owner's,** beside ours and never in their place: `sudo ovdj-kit key FILE`. It takes somebody who can log in to the box as an admin.
- **The file says whose it is** (`channel own`), as for our two keys: the owner's key never makes a release or a nightly build.
- **An update keeps the key, and a box that is emptied forgets it.** The system that runs stays, also when it is the owner's own: whoever passes such a box on puts OV DJ's card or update in first.
- **Nothing is locked:** the SD card may always be written anew with any system, without a key, and we do not hinder or warn against it.
- **Each system says where its own source is,** set when it is built, and the box shows it. One that was not told says that it does not know, and never points to ours.

## Consequences

- Whoever has the owner's key can make an update that this box takes. That is the owner's to look after.
- Our release with a higher number replaces the owner's own version, when somebody installs it.
- A new way to install an update must ask for a signature from one of the three.

## Where it is in the code

`packaging/kit/image/files/usr/libexec/ovdj/ovdj-update` (`own`, `signed`, `source`), `packaging/kit/ovdj-kit` (`key`), `clients/ovcp-web/free.js`, and [Your own software on the box](../../packaging/kit/YOUR-OWN.md). RP-244, KT-53 to KT-55.
