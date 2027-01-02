#!/bin/bash
# The kit's image, set up and used, and then emptied (#666): is anything of whoever had it left in its files? The image's own users, engine and
# programs, in a container. Every secret is looked for by what it is, in every file, and not only where it is known to be.
#   packaging/kit/image/test-empty.sh IMAGE
set -euo pipefail
if [ "${1:-}" != inside ]; then
    exec podman run --rm -v "$(realpath "$0"):/test-empty.sh:ro,Z" "$1" bash /test-empty.sh inside
fi
# never on a computer of somebody's: this deletes everything
[ -e /run/.containerenv ] || { echo "only in a container" >&2; exit 1; }
bad() { echo "FAILED: $*" >&2; exit 1; }

mkdir -p /tmp/bin /tmp/card /var/home /var/roothome
for c in iw systemctl firewall-cmd loginctl hostnamectl sysctl; do printf '#!/bin/sh\n' >/tmp/bin/$c; done
printf '#!/bin/sh\ncase "$*" in *"-f TYPE device") echo wifi ;; esac\n' >/tmp/bin/nmcli
cat >/tmp/bin/runuser <<'EOS'
#!/bin/sh
case "$*" in *" restart ovdj-engine.service")
    setpriv --reuid ovdj --regid ovdj --init-groups env HOME=/home/ovdj ovdj-engine --config /home/ovdj/.config/ovdj/default.toml --ws 127.0.0.1:5993 >/tmp/engine 2>&1 & echo $! >/tmp/pid ;;
    *"systemctl --user"*) ;;
    *) exec /usr/sbin/runuser "$@" ;;   # the setup writes its files as that user (#891)
esac
EOS
chmod +x /tmp/bin/*
export PATH=/tmp/bin:$PATH OVDJ_CARD=/tmp/card

first() { rm -f /tmp/first; /usr/libexec/ovdj/ovdj-kit-first-start >/tmp/first 2>&1 || { cat /tmp/first /tmp/engine >&2; bad "the first start"; }; }
psk() { sed -n 's/^psk=//p' /etc/NetworkManager/system-connections/ovdj-own.nmconnection; }
ovcp() {   # COMMAND: the reply's second line
    local a='' b=''
    exec 4<>/dev/tcp/127.0.0.1/5270
    printf 'HELLO 0.1 test\r\nREQ x%s %s\r\n' $RANDOM "$1" >&4
    while read -r -t 10 a <&4; do [[ $a != "RES x"* ]] || break; done
    read -r -t 5 b <&4 || true
    exec 4>&-
    [[ $a == *" 20"* ]] || bad "$1: $a"
    echo "$b"
}

# somebody has it: a venue's network, an admin, a paired screen, a song, a session, a game with something played
cp /usr/share/ovdj/kit/ovdj-kit.txt /tmp/new.txt
printf 'country = NO\nname = Hemmaplan-W\npassword = hemligt-own-1\nadmin = hemligt-admin-2\nupdates = release\n' >/tmp/card/ovdj-kit.txt
first
printf '[connection]\nid=OV DJ venue\n[wifi]\nssid=Bortaplan-W\n[wifi-security]\npsk=hemligt-venue-3\n' >/etc/NetworkManager/system-connections/ovdj-venue.nmconnection
cp /home/ovdj/Music/goals/red-light.* "/home/ovdj/Music/Egen-song-4.flac"
pin=$(ovcp PAIR | sed 's/.*"pin":"\([0-9]*\)".*/\1/')
token=$(ovcp "PAIR $pin \"Surfplatta-5\"" | sed 's/.*"token":"\([0-9a-f]*\)".*/\1/')
[ ${#token} = 64 ] || bad "no token: $token"
ovcp 'SESSION SAVE "Session-6"' >/dev/null
ovcp 'PLAY 1-60' >/dev/null; sleep 2; ovcp 'STOP 1-60' >/dev/null; sleep 2
mkdir -p /home/ovdj/.local/share/ovdj/spotify /var/log/journal/1 /var/lib/NetworkManager /var/lib/ovdj-update
echo '{"token":"hemligt-spotify-7"}' >/home/ovdj/.local/share/ovdj/spotify/web-login.json
echo '{"sealed":"hemligt-spotify-8"}' >/home/ovdj/.local/share/ovdj/spotify/kept-login.json
cat /tmp/first >/var/log/journal/1/system.journal; echo "PIN $pin hemligt-log-8" >>/var/log/journal/1/system.journal
echo hemligt-lease-9 >/var/lib/NetworkManager/a.lease
hash=$(sed -n 's/^admin:\([^:]*\):.*/\1/p' /etc/shadow)
[ -s /home/ovdj/.local/share/ovdj/ovcp-play-log.txt ] || bad "nothing in the play log"
grep -q '"kind":"play"' /home/ovdj/.local/share/ovdj/ovcp-play-log.txt || bad "no play in the play log"
sleep 2; kill "$(cat /tmp/pid)"; sleep 1

left() {   # the files with any of it, or with its name
    grep -rlaF -D skip -e hemligt- -e "$token" -e "$hash" -e "$(printf %s "$hash" | cut -c1-40)" -e Hemmaplan-W -e Bortaplan-W -e Surfplatta-5 -e Session-6 -e Egen-song-4 \
        /etc /var /tmp/card /root /home /opt /usr/local /srv 2>/dev/null || true
    find /etc /var /tmp/card -name '*Session-6*' -o -name '*session-6*' -o -name '*Egen-song-4*' -o -name 'ovcp-*'
}
before=$(left | sort -u)
for f in ovcp-screens.json ovdj-own ovdj-venue web-login.json kept-login.json Egen-song-4 session-6 /etc/shadow ovdj-label.txt system.journal; do
    grep -q -- "$f" <<<"$before" || bad "this test tells nothing: no $f in $before"
done
old=$(psk)

touch /var/lib/ovdj-kit-empty
/usr/libexec/ovdj/ovdj-empty now || bad "it does not end"
[ ! -e /run/ovdj-empty ] || bad "it says that something is left"
after=$(left)
[ -z "$after" ] || bad "left: $after"
if grep -qE '^(ovdj|admin):' /etc/passwd /etc/shadow /etc/group; then bad "somebody may still log in"; fi
cmp <(tr -d '\r' </tmp/card/ovdj-kit.txt) /tmp/new.txt || bad "ovdj-kit.txt is not as on a new card"
echo "ok nothing of $(wc -l <<<"$before") files is left"

first
[[ $(psk) =~ ^[a-z]{5}(-[a-z]{5}){2}$ ]] && [ "$(psk)" != "$old" ] || bad "no new Wi-Fi password: $(psk)"
[ -e /etc/ovdj-kit/as-it-came ] || bad "it does not say that it is new"
grep -q "$(psk)" /tmp/card/ovdj-label.txt || bad "no label"
[[ $(ovcp PAIRED) != *name* ]] || bad "a device is paired: $(ovcp PAIRED)"
[ -e /home/ovdj/Music/goals ] || bad "no sample songs"
echo "ok it is as new, with a Wi-Fi password of its own"
