# Your own software on the box

OV DJ is free software under the [GNU General Public License, version 3](../../LICENSE). The box is yours: you may read its software, change it and run what you made on it.
Nothing in the box stops that. This page is the "Installation Information" that the licence asks for.

## Where the source is

- **OV DJ:** **Setup › OV DJ Engine** in OV DJ Web says which version the box runs, and has the address of the source of just that version, with the files that build its system. On the box itself:
  `cat /usr/share/ovdj/kit/version /usr/share/ovdj/kit/source`.
- **The rest of the system** is Fedora's packages. The list of them, with each one's version, licence and source, is the file `ovdj-kit-VERSION-aarch64.cdx.json` beside the
  [release](https://github.com/fa1k3n/ovdj/releases). `packaging/kit/image/parts.py sources FILE` writes the address of each source.
- **What starts the Raspberry Pi** (its firmware, and U-Boot) is Fedora's too, and is listed in `ovdj-firmware.txt` on the SD card.

**The offer:** if you cannot get the source there, write to <johan@falkenproduktion.se>. For three years after we sold the box, and for as long as we support it, anybody who asks gets
the whole source of its version, for no more than it costs us to send it.

## The licences

| Of | Where |
|---|---|
| OV DJ | `/usr/share/licenses/ovdj-engine/LICENSE` on the box, and `LICENSE` here |
| What is built into OV DJ Engine | `/usr/share/licenses/ovdj-engine/LICENSES-crates.txt`, with their texts. Their names are also in `ovdj-engine-VERSION.cdx.json` beside the release |
| Each Fedora package | `/usr/share/licenses/NAME` on the box. `rpm -qa --qf '%{NAME}: %{LICENSE}\n'` lists them all |

Google's Widevine, for Spotify, is not free software and not in the box: whoever wants it fetches it from Google.

## Build your own

You need a computer with a 64-bit ARM processor and Fedora 45, as the box has. A Raspberry Pi will do, but it takes hours.

```
git clone https://github.com/fa1k3n/ovdj && cd ovdj
git switch --detach v1.0.1                     # the version that you start from
sudo dnf install rpm-build dnf-plugins-core podman openssl
sudo dnf builddep packaging/ovdj.spec
packaging/rpmbuild-here.sh dist                # the packages, with their tests
sudo podman build -f packaging/kit/image/Containerfile \
    --build-arg VERSION=1.0.1.1 --build-arg SOURCE=https://example.org/my-ovdj -t ovdj-kit .
```

- **VERSION** is numbers only, at most four, and higher than what the box runs.
- **SOURCE** is where your source is. The box shows it. If you give the box to somebody else, the licence asks you for it too.

**Without such a computer:** fork the repository on GitHub, turn on Actions in your fork, and run the workflow **Nightly RPMs** on your branch. It does the same as for our builds, and
after some hours the run has `ovdj-kit-card-aarch64`, the SD card.

The system is built from Fedora's newest packages that day, so some are newer than in our release.

## Install it

Save your songs first, whichever way you choose.

### Write the SD card anew

It works on every box, and needs no key and no password. Everything on the card is erased.

```
sudo packaging/kit/image/make-card.sh localhost/ovdj-kit ovdj-kit.raw
```

Write the file to a card as in [the guide](GUIDE.md#from-the-ready-card-image). Keep our card as it is, and you can go back by putting it in again.

### Or sign your own updates

Then the box takes your updates as it takes ours, from a USB stick or from **Setup › OV DJ Engine**, and keeps its songs and settings. It goes back by itself if OV DJ Engine does not start in yours.

1. **You need to log in to the box,** as `admin`. Its password is chosen in `ovdj-kit.txt` before the first start. If nobody chose one, write the card anew with one.
2. Make a key, once, on your own computer. Keep `my-key.pem` to yourself: whoever has it can make an update that your box takes.

   ```
   openssl genpkey -algorithm ed25519 -out my-key.pem
   openssl pkey -in my-key.pem -pubout -out my-key.pub
   ```

3. Give the box the public half:

   ```
   scp my-key.pub admin@ovdj.local:
   ssh -t admin@ovdj.local sudo ovdj-kit key my-key.pub
   ```

4. Make the update of what you built, and install it as [the guide](GUIDE.md) says:

   ```
   sudo podman save --format oci-dir -o oci localhost/ovdj-kit && sudo chown -R "$USER" oci
   packaging/kit/image/make-update.py --channel own --key my-key.pem --version 1.0.1.1 --arch aarch64 oci my-own.ovdj-update
   ```

`sudo ovdj-kit key` says which key the box takes beside ours, and `sudo ovdj-kit key off` takes it away. A box that is emptied forgets it.

**Before you pass the box on:** emptying it does not take your own system away. Write our card anew, or install our update, and then empty it.

## What is different then

- **Our updates still work** when their number is higher than yours, and they then take the place of your software. To stay on yours, do not install them.
- **We do not test or support what you changed,** and you have to mend security holes in it yourself. Put our card or our next update in, and the box is as we support it again.
- **The radio:** the rules for Wi-Fi hold for your software too. If you change the radio's country, channels or power, you answer for it.
