#!/bin/bash
# Tests ovdj-kit (#147) without a Pi and without touching this computer: another root folder, stand-ins for the commands
# that change a system, and the real server.
#   packaging/kit/test.sh ENGINE SHARE   the engine, and what samples.py made
set -euo pipefail
engine=$(realpath "$1")
share=$(realpath "$2")
here=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d)
server=
trap 'kill $(jobs -p) $server 2>/dev/null || true; rm -rf "$T"' EXIT
export OVDJ_KIT_ROOT=$T/root OVDJ_KIT_SHARE=$share OVDJ_KIT_PORT=5992 LOG=$T/log T
export PATH=$T/bin:$PATH
mkdir -p "$T/bin" "$T/root/run" "$T/root/etc"; : >"$LOG"; echo root:x:0: >"$T/root/etc/group"
own=$T/root/etc/NetworkManager/system-connections/ovdj-own.nmconnection
venue=${own/own/venue}
home=$T/root/home/ovdj

for c in useradd usermod chpasswd chown sysctl iw hostnamectl loginctl systemd-sysusers firewall-cmd systemctl runuser; do
    printf '#!/bin/sh\necho "%s $*" >>"$LOG"\n' $c >"$T/bin/$c"
done
# Engine, which runs beside the test, asks "iw dev" for Health whenever it likes: that is nothing of the kit's, which only sets the country
printf '#!/bin/sh\n[ "$1" = dev ] || echo "iw $*" >>"$LOG"\n' >"$T/bin/iw"
echo '[ "$1" != --get-default-zone ] || echo public' >>"$T/bin/firewall-cmd"
mkdir -p "$T/root/etc/avahi"; avahi=$T/root/etc/avahi/avahi-daemon.conf
printf '[server]\nuse-ipv4=yes\n[publish]\npublish-hinfo=no\n#publish-aaaa-on-ipv4=yes\n#publish-a-on-ipv6=no\n[reflector]\n' >"$avahi"
echo 'case "$1 $2 $3 $4" in "-u ovdj -- "sed | "-u ovdj -- "sh | "-u ovdj -- "mkdir | "-u ovdj -- "cp | "-u ovdj -- "tee) shift 3; exec "$@" ;; esac; echo "alsa_output.usb-card.analog-stereo  USB card"' >>"$T/bin/runuser"
echo 'case "$*" in *"--user stop ovdj-engine.service") [ ! -e "$T/no-stop" ] ;; esac' >>"$T/bin/runuser"
echo '[ "$1" = -u ] && [ "$2" = ovdj ] && { [ -e "$T/user" ] && echo 1001 || exit 1; exit; }; exec /usr/bin/id "$@"' >"$T/bin/id"
echo 'touch "$T/user"' >>"$T/bin/useradd"
printf '#!/bin/sh\n[ "$1 $2" != "group $(cat "$T/no-group" 2>/dev/null)" ] && echo "$2:x:63:"\n' >"$T/bin/getent"
# the service that brings the kit's own network back is on, unless $T/unwatched is there; enable turns it on
echo 'case "$*" in "start ovdj-kit-reset.service") [ ! -e "$T/reset-ends" ] || { mkdir -p "$T/root/run"; cat "$T/reset-ends" >"$T/root/run/ovdj-reset"; exit 1; } ;; esac' >>"$T/bin/systemctl"
echo 'case "$*" in "-q is-enabled ovdj-kit-network.service") [ ! -e "$T/unwatched" ] ;; "enable --now ovdj-kit-network.service") rm -f "$T/unwatched" ;; "-q is-enabled ovdj-kit-closed.service") [ ! -e "$T/not-closed" ] ;; esac' >>"$T/bin/systemctl"
cat >"$T/bin/nmcli" <<'N'
echo "nmcli $*" >>"$LOG"
. "$T/power"
# more than a pipe holds: what is looked for is found although nmcli is still writing
many() { printf "$1\\n%.0s" {1..12000}; }
case "$*" in
    *"-f TYPE device") [ -e "$T/no-wifi" ] || echo wifi; many ethernet ;;
    *'up OV DJ venue') [ ! -e "$T/wrong-password" ] ;;
    *'up OV DJ kit') [ ! -e "$T/no-own" ] ;;
    *'show --active') echo lo:activated; if [ -e "$T/on-venue" ]; then echo "OV DJ venue:activated"; elif [ ! -e "$T/on-nothing" ]; then echo "OV DJ kit:activated"; fi; many bridge:activated ;;
    *'IP4.ADDRESS connection show OV DJ venue') echo 192.168.7.31/24 ;;
    'connection delete OV DJ venue') /usr/bin/rm -f "$T/root/etc/NetworkManager/system-connections/ovdj-venue.nmconnection" ;;
    *'wifi list --rescan yes') echo "80:WPA2:Norrvik: Arena" ;;
esac
N
# the power goes before the step whose number is in $T/cut: a step is a command that changes a file or asks NetworkManager
cat >"$T/power" <<'P'
if [ -e "$T/cut" ]; then
    left=$(($(cat "$T/cut") - 1)); echo $left >"$T/cut"
    [ $left -ne 0 ] || kill -9 -- "-$(cut -d' ' -f5 /proc/$$/stat)"
fi
P
for c in mv rm shred; do printf '#!/bin/sh\n. "$T/power"\nexec /usr/bin/%s "$@"\n' $c >"$T/bin/$c"; done
echo 'read -r p; case $p in password1) echo "$p: it is based on a dictionary word" ;; *) echo "$p: OK" ;; esac' >"$T/bin/cracklib-check"
sed -i '1{/^#!/!s/^/#!\/bin\/sh\n/}' "$T/bin/id" "$T/bin/nmcli" "$T/bin/cracklib-check"
chmod +x "$T/bin/"*

[ -e "$share/wireplumber.conf" ] || cp "$here/hardware/wireplumber.conf" "$share/"
cp "$here/level.py" "$here/levels" "$share/"

n=0
ok() { n=$((n + 1)); echo "ok $*"; }
bad() { echo "FAILED: $*" >&2; tail -5 "$T/out" >&2 || true; exit 1; }
kit() { "$here/ovdj-kit" "$@" >"$T/out" 2>&1; }
refused() { local why=$1; shift; if kit "$@"; then bad "should be refused: $*"; fi; grep -qF -- "$why" "$T/out" || bad "no \"$why\" for: $*"; }
says() { grep -qF -- "$1" "${2:-$T/out}" || bad "no \"$1\" in ${2:-the answer}"; }
# NetworkManager itself reads the file, and says what it has for a key
nm() { if [ -x /usr/bin/nmcli ]; then /usr/bin/nmcli --offline connection modify connection.autoconnect yes <"$1" | sed -n "s/^$2=//p"; else sed -n "s/^$2=//p" "$1"; fi; }
same() { [ "$1" = "$2" ] || bad "\"$1\" is not \"$2\""; }

touch "$T/no-wifi"; refused "no Wi-Fi" setup; rm "$T/no-wifi"
[ ! -e "$T/user" ] || bad "a user on a computer without Wi-Fi"
refused "8 to 63" setup --password short
refused "first that are guessed" setup --password password1
refused "1 to 32" setup --name "a name that is much too long for a network"
refused "cannot be read" setup --name $'B\xe5set'
refused "two letters" setup --country Sweden
refused "not set up yet" wifi own
ok "a wrong setup is refused before anything changes"

mkdir -p "$home/Music/goals" "$home/.config/ovdj"
start() {
    # beyond this computer, as on a kit, or there is no PIN at all; and with what the kit's package gives the service
    # (its encrypted ports are other ones here)
    # shellcheck disable=SC2046   # several words, one for each setting
    env $(sed -n 's/^Environment=//p' "$here/ovdj-engine-kit.conf" | sed 's/:5273/:5997/; s/:443/:5998/') \
        "$engine" --config "$home/.config/ovdj/default.toml" --media "$home/Music" --data "$T/data" --listen 0.0.0.0:5992 --ws 127.0.0.1:5993 >"$T/server" 2>&1 &
    server=$!
}
# the server starts when the setup file is there, as systemd would start it
(until [ -s "$home/.config/ovdj/default.toml" ]; do sleep 0.1; done; sleep 0.3; touch "$T/go") &
{ until [ -e "$T/go" ]; do sleep 0.1; done; start; echo $server >"$T/pid"; wait; } &
kit setup --country se || bad "setup"
server=$(cat "$T/pid")
says "the sample game is loaded"; says "http://ovdj.local"
for c in "loginctl enable-linger ovdj" "systemctl --user enable ovdj-engine.service" "hostnamectl set-hostname ovdj" "usermod -aG audio ovdj" "usermod -aG pipewire ovdj" "iw reg set SE" "usermod -aG gpio ovdj" "systemctl enable --now ovdj-kit.socket ovdj-kit-network.service ovdj-panel.service"; do says "$c" "$LOG"; done
same "$(tail -1 "$LOG")" "nmcli --wait 30 connection up OV DJ kit"
mine=$home/.config/wireplumber/wireplumber.conf.d/60-ovdj-kit.conf
says "priority.session = 3000" "$mine"; ! grep -q "default-sink-volume =" "$mine" || bad "the user's own file wins over the output level"
[ -e "$T/root/etc/ovdj-kit/as-it-came" ] || bad "a new kit does not say that nobody has set it up"
[ "$(grep -n "enable --now ovdj-kit-closed.service" "$LOG" | head -1 | cut -d: -f1)" -lt "$(grep -n "connection up OV DJ kit" "$LOG" | head -1 | cut -d: -f1)" ] || bad "its networks are not kept apart before its own starts (#669)"
ok "a kit is set up, and its network comes last"

same "$(grep -c ^audio: "$T/root/etc/group")" 1
same "$(stat -c '%s %a' "$home/.config/pulse/cookie")" "256 600"
ok "its user may use the sound card, and PipeWire lets the Engine in"

# the cable (#653): whatever the wired connection is called, it is in the default zone
says "firewall-cmd -q --set-default-zone=ovdj-cable" "$LOG"
same "$(cat "$T/root/etc/ovdj-kit/zone-before")" public
same "$(tr '\n' '|' <"$avahi")" "[server]|use-ipv4=yes|[publish]|publish-a-on-ipv6=yes|publish-aaaa-on-ipv4=no|publish-hinfo=no|[reflector]|"
for w in '"https"' '"mdns"' '"ssh"' '"5273"' 'port="80" protocol="tcp" to-port="443"'; do says "$w" "$here/ovdj-cable.xml"; done
! grep -q '"http"\|"5270"' "$here/ovdj-cable.xml" || bad "the venue's network is let in without encryption (#664)"
for w in '"http"' '"https"' '"5270"' '"5273"'; do says "$w" "$here/ovdj.xml"; done
! grep -q '"dhcp"\|"dns"' "$here/ovdj-cable.xml" || bad "the kit gives out addresses on the venue's network"
: >"$LOG"; touch "$T/not-closed"; kit start || bad "start"; rm "$T/not-closed"
says "systemctl enable --now ovdj-kit-closed.service" "$LOG"
! grep -q 'set-default-zone\|avahi' "$LOG" || bad "the zone that somebody chose afterwards is taken away at the next start"
ok "screens reach it by a cable, and ovdj.local is its IPv4 address"

# the music waits for the sound's part at every start (#833): it asks nothing of the network, the firewall or systemd, which are not there yet
rm -f "$T/root/etc/ovdj-kit/zone-before"; : >"$LOG"; kit start sound || bad "start sound"
! grep -qE 'systemctl|firewall-cmd|nmcli|iw ' "$LOG" || bad "the music waits for: $(grep -E 'systemctl|firewall-cmd|nmcli|iw ' "$LOG")"
says "usermod -aG audio ovdj" "$LOG"
: >"$LOG"; kit start network || bad "start network"
says "firewall-cmd -q --set-default-zone=ovdj-cable" "$LOG"; ! grep -q usermod "$LOG" || bad "the sound is set up twice"
! grep -q "systemctl enable" "$LOG" || bad "systemd reads all its files anew at every start"
refused "ovdj-kit wifi own" start quickly
ok "at a start the sound waits for no network"

# as a version before #645 left it
: >"$T/root/etc/group"; rm -r "$home/.config/pulse"; : >"$LOG"
kit start || bad "start"
same "$(grep -c ^audio: "$T/root/etc/group")" 1
says "usermod -aG audio ovdj" "$LOG"
says "usermod -aG pipewire ovdj" "$LOG"
same "$(stat -c '%s %a' "$home/.config/pulse/cookie")" "256 600"
ok "a kit from an older version may use the sound card from its next start"
: >"$T/root/etc/group"; echo pipewire >"$T/no-group"; : >"$LOG"
kit start || bad "start without a group"
says "there is no group pipewire here"
says "usermod -aG audio ovdj" "$LOG"; ! grep -q "aG pipewire" "$LOG" || bad "a group that is not there"
rm "$T/no-group"
ok "a system without PipeWire's group does not stop the kit's start"

same "$(stat -c %a "$own")" 600
same "$(nm "$own" ssid)" "OV DJ"; same "$(nm "$own" mode)" ap; same "$(nm "$own" zone)" ovdj
same "$(nm "$own" address1)" 10.42.0.1/24
[[ $(nm "$own" psk) =~ ^[a-z]{5}(-[a-z]{5}){2}$ ]] || bad "the password"
says "ws_port = 80" "$home/.config/ovdj/default.toml"
same "$(nm "$own" key-mgmt)" wpa-psk
ok "its own network: WPA2, a fixed address and a password for the label"


ovcp() {   # the reply to a command, and the line after it when there is one
    local a='' b='' id=x$RANDOM
    exec 4<>/dev/tcp/127.0.0.1/5992
    printf 'HELLO 0.1 test\r\nREQ %s %s\r\n' $id "$1" >&4
    while read -r -t 5 a <&4; do [[ $a != "RES $id "* ]] || break; done
    read -r -t 0.3 b <&4 || true
    exec 4>&-
    echo "$a $b"
}
info=$(ovcp INFO)
[[ $info == *'"goals/red-light"'* && $info == *'"sfx/arena-horn"'* && $info == *'"organ/entry-of-the-gladiators"'* && $info != *'"missing":true'* ]] || bad "the lanes: $info"
[[ $(ovcp 'PLAY 1-60') == *"202 PLAY OK"* ]] || bad "no goal song: $(ovcp "PLAY 1-60")"
sleep 0.3
[[ $(ovcp INFO) == *'"foreground":{'*'"clip":"goals/red-light"'* ]] || bad "the goal song does not play"
ovcp 'STOP 1-60' >/dev/null
ok "the sample game: every song is there, and a press plays the goal song"

# two other kits at their first start, with nothing written on the card: each has a password of its own (#589)
for other in 1 2; do
    mkdir -p "$T/other-$other/run" "$T/other-$other/etc"; : >"$T/other-$other/etc/group"
    OVDJ_KIT_ROOT=$T/other-$other kit setup --country SE --name "OV DJ" || bad "the first start of kit $other"
    psk=$(nm "$T/other-$other/${own#"$T/root/"}" psk)
    [[ $psk =~ ^[a-z]{5}(-[a-z]{5}){2}$ ]] || bad "the password of kit $other: $psk"
    says "Password:  $psk"
    [[ " ${psks:-$(nm "$own" psk)} " != *" $psk "* ]] || bad "two kits have the password $psk"
    psks="${psks:-$(nm "$own" psk)} $psk"
done
ok "each kit makes a Wi-Fi password of its own at its first start"

kit pin || bad "pin"
grep -qE '^PIN: [0-9]{6} ' "$T/out" || bad "no PIN"
cp "$T/out" "$T/pin"
says "this log does not" "$T/server"
if grep -qF "$(sed -n 's/^PIN: \([0-9]*\).*/\1/p' "$T/pin")" "$T/server" || grep -q "pairing PIN" "$T/server"; then bad "the PIN is in the log"; fi
ok "the PIN for a new device, and not in the log"

# encrypted (#664), with a key of its own, which nobody else reads
says "encrypted on 0.0.0.0:5997 (TCP) and https://0.0.0.0:5998" "$T/server"
same "$(stat -c %a "$T/data/ovcp-secure.json")" 600
python3 - <<'P' || bad "it is not encrypted"
import socket, ssl
c = ssl.create_default_context(); c.check_hostname = False; c.verify_mode = ssl.CERT_NONE
for port, ask, has in (5997, b"HELLO 0.1 desk\r\n", b"201 HELLO OK"), (5998, b"GET /nothing HTTP/1.1\r\nHost: ovdj.local\r\n\r\n", b"HTTP/1.1 404"):
    s = c.wrap_socket(socket.create_connection(("127.0.0.1", port), 5), server_hostname="ovdj.local"); s.sendall(ask)
    assert s.recv(999).startswith(has), port
P
ok "encrypted ways in, with a key of its own"

refused "pair it first" admin "Stand 3"
[[ $(ovcp "PAIR $(sed -n 's/^PIN: \([0-9]*\).*/\1/p' "$T/pin") \"Stand 3\"") == *"201 PAIR OK"* ]] || bad "not paired"
kit admin "Stand 3" || bad "admin"
[[ $(ovcp PAIRED) == *'"admin":true'* ]] || bad "no admin: $(ovcp PAIRED)"
kit admin "Stand 3" off || bad "admin off"
[[ $(ovcp PAIRED) != *'"admin":true'* ]] || bad "still an admin"
refused "without quotes" admin 'a" ON'
ok "a paired device is made an admin, and is one no longer"

password=$(nm "$own" psk)
kit setup --name "Vår läktare" || bad "setup again"
says "the shortcuts there are stay"
same "$(nm "$own" psk)" "$password"
says "Vår läktare"
kit setup --password 'a\b c$"d#=1' || bad "a password with signs"
[ ! -x /usr/bin/nmcli ] || same "$(/usr/bin/nmcli --offline connection modify connection.id x <"$own" | sed -n 's/^psk=//p')" 'a\\b c$"d#=1'
kit label; says 'a\b c$"d#=1'
ok "set up again: the shortcuts, the songs and the password stay"

echo 'arena1234' | kit wifi join "Norrvik Arena" || bad "join"
same "$(nm "$venue" ssid)" "Norrvik Arena"; same "$(stat -c %a "$venue")" 600; same "$(nm "$venue" autoconnect-priority)" 10
# plain text goes on its own network alone (#664), also on a kit that was on the venue's before that
same "$(nm "$venue" zone)" ovdj-cable
sed -i 's/^zone=.*/zone=ovdj/' "$venue"; kit start || bad "start"
same "$(nm "$venue" zone)" ovdj-cable; same "$(nm "$venue" ssid)" "Norrvik Arena"; same "$(nm "$own" zone)" ovdj
kit setup || bad "setup on the venue's network"
[ "$(tail -1 "$LOG")" != "nmcli --wait 30 connection up OV DJ kit" ] || bad "setup threw the kit off the venue's network"
kit wifi own || bad "own"; [ ! -e "$venue" ] || bad "the venue's network is still there"
touch "$T/wrong-password"
if echo 'wrong1234' | kit wifi join "Norrvik Arena"; then bad "joined with a wrong password"; fi
says "makes its own network again"; [ ! -e "$venue" ] || bad "the wrong password is kept"
same "$(tail -1 "$LOG")" "nmcli --wait 30 connection up OV DJ kit"
! grep -q 'arena1234\|wrong1234' "$LOG" || bad "a password on a command line"
ok "the venue's network, and back when it cannot be joined"

asks() { printf '%s\n%s\n%s\n' "$@" | "$here/ovdj-kit" answer >"$T/out" 2>"$T/journal" || true; }
asks state '' ''
same "$(head -1 "$T/out")" ok; says "wifi own"; says "own Vår läktare"; says 'password a\b c$"d#=1'; says "address 10.42.0.1"
# it stays on the venue's network, and says so when that is gone (#657)
[ ! -e "$venue" ] || bad "a venue already"
rm "$T/wrong-password"
same "$(nm "$own" autoconnect)" ""
kit wifi join "Norrvik Arena" <<<arena1234 || bad "join"
grep -qx autoconnect=false "$own" || bad "NetworkManager takes the kit's own network when it misses the venue's once"
grep -qx autoconnect-retries=0 "$venue" || bad "it gives up the venue's network"
told=$T/root/run/ovdj-network; touch "$T/on-venue"; : >"$LOG"
# 6 s: a busy computer takes seconds for the steps below, in which the network may not be taken for gone
OVDJ_KIT_FIRST=6 OVDJ_KIT_GONE=6 OVDJ_KIT_LOOK=0.2 "$here/ovdj-kit" watch >"$T/watched" 2>&1 & watching=$!
until_told() { touch "$told"; for _ in {1..60}; do [ "$(tr '\n' '|' 2>/dev/null <"$told" || true)" != "$1" ] || return 0; sleep 0.1; done; bad "it tells $(cat "$told"), and not $1"; }
until_told "wifi venue|venue Norrvik Arena|address 192.168.7.31|"
mv "$T/on-venue" "$T/on-nothing"; until_told "wifi venue|venue Norrvik Arena|"
sleep 0.5; mv "$T/on-nothing" "$T/on-venue"; until_told "wifi venue|venue Norrvik Arena|address 192.168.7.31|"
sleep 6.5; ! grep -q "up OV DJ kit" "$LOG" || bad "it left the venue's network, which came back at once"
mv "$T/on-venue" "$T/on-nothing"
for _ in {1..200}; do if grep -q "up OV DJ kit" "$LOG"; then break; fi; sleep 0.1; done
rm "$T/on-nothing"; until_told "wifi own|venue Norrvik Arena|address 10.42.0.1|"
says "Norrvik Arena is gone" "$T/watched"
kill $watching; wait $watching 2>/dev/null || true
kit wifi own || bad "own"; ! grep -q autoconnect=false "$own" || bad "its own network does not start by itself"
touch "$T/wrong-password"
ok "it stays on the venue's network until that is gone, and says so"

# the power goes at any step of a change: the kit has a network at the next start (#662)
lost() { [ ! -e "$venue" ] && grep -qx autoconnect=false "$own"; }
cuts=0
change() {   # the change, begun on a venue's network, with the power gone before step 1, 2, 3 … until there is no such step
    local step=0 gone
    while true; do
        step=$((step + 1)); /usr/bin/rm -f "$T/wrong-password"
        kit wifi join "Norrvik Arena" <<<arena1234 || bad "join"
        [ "$1" != join ] || touch "$T/wrong-password"
        echo $step >"$T/cut"
        setsid -w "$here/ovdj-kit" wifi "$@" <<<wrong1234 >"$T/out" 2>&1 || true   # its "Killed" is the test's own
        gone=$(cat "$T/cut"); /usr/bin/rm -f "$T/cut"
        ! lost || bad "no network after a power cut before step $step of: wifi $*"
        if [ "$gone" -gt 0 ]; then break; fi
        cuts=$((cuts + 1))
    done
}
change own; change join "Another Arena"
[ $cuts -ge 10 ] || bad "only $cuts power cuts"
/usr/bin/rm -f "$T/wrong-password"; kit wifi own || bad "own"
# a kit that an older version left like that gets its network back
sed -i s/^autoconnect-priority=0$/autoconnect=false/ "$own"; lost || bad "not a kit without a network"; : >"$LOG"
OVDJ_KIT_LOOK=0.2 "$here/ovdj-kit" watch >"$T/watched" 2>&1 & watching=$!
for _ in {1..60}; do if grep -q "up OV DJ kit" "$LOG"; then break; fi; sleep 0.1; done
kill $watching; wait $watching 2>/dev/null || true
! lost || bad "it stays without a network"; says "up OV DJ kit" "$LOG"
ok "a network after a power cut at any step ($cuts), and for a kit that had none"

# a kit updated with dnf, where the service that watches is not on (#663)
touch "$T/unwatched"; kit wifi join "Norrvik Arena" <<<arena1234 || bad "join"
[ ! -e "$T/unwatched" ] || bad "nobody brings the kit's own network back when the venue's is gone"
grep -qx autoconnect=false "$own" || bad "its own network starts beside the venue's"
printf '#!/bin/sh\n[ "$*" != "-q is-enabled ovdj-kit-network.service" ] && [ "$*" != "enable --now ovdj-kit-network.service" ]\n' >"$T/bin/systemctl.off"; chmod +x "$T/bin/systemctl.off"
mv "$T/bin/systemctl" "$T/bin/systemctl.on"; mv "$T/bin/systemctl.off" "$T/bin/systemctl"
kit wifi join "Norrvik Arena" <<<arena1234 || bad "join without the service"
! grep -q autoconnect=false "$own" || bad "without the service nothing starts the kit's own network"
mv "$T/bin/systemctl.on" "$T/bin/systemctl"; kit wifi own || bad "own"; touch "$T/wrong-password"
ok "its own network comes back also on a kit that was updated with dnf"

asks scan '' ''; says "80:WPA2:Norrvik: Arena"
asks join "Norrvik Arena" wrong1234
same "$(tr '\n' '|' <"$T/out")" "ok|no the kit could not join Norrvik Arena, and makes its own network again|"
rm "$T/wrong-password"
asks join "Norrvik Arena" arena1234; same "$(tr '\n' '|' <"$T/out")" "ok|done|"; same "$(nm "$venue" ssid)" "Norrvik Arena"
touch "$T/on-venue"; asks state '' ''; says "wifi venue"; says "venue Norrvik Arena"; says "address 192.168.7.31"; rm "$T/on-venue"
asks own "OV DJ" newpass99; says "done"; same "$(nm "$own" psk)" newpass99; same "$(nm "$own" ssid)" "OV DJ"; [ ! -e "$venue" ] || bad "still on the venue's network"
touch "$T/no-own"; asks own "Other" otherpass1; says "keeps OV DJ"; same "$(nm "$own" ssid)" "OV DJ"; same "$(nm "$own" psk)" newpass99; rm "$T/no-own"
asks own "" ""; says "done"; same "$(nm "$own" psk)" newpass99

# as it came until somebody chooses its network, and the country goes with that (#641)
new=$T/root/etc/ovdj-kit/as-it-came; reg=$T/root/etc/modprobe.d/ovdj-kit.conf
[ ! -e "$new" ] || bad "a kit with a password of somebody's own is as it came"
asks state '' ''; says "country SE"; ! grep -q "^new" "$T/out" || bad "as it came"
touch "$new"; asks state '' ''; says "new yes"
asks own "" ""; [ -e "$new" ] || bad "its own network again is no choice"
touch "$T/no-own"; asks "own NO" "Other" otherpass1; [ -e "$new" ] || bad "a change that failed is no choice"; says "regdom=SE" "$reg"
# with no country before there is none after it either, and the radio is told so (#699)
rm "$reg"; : >"$LOG"; asks "own NO" "Other" otherpass1; says "keeps OV DJ"; [ ! -e "$reg" ] || bad "a country stays after a change that failed"
same "$(grep '^iw' "$LOG" | tail -1)" "iw reg set 00"; asks state '' ''; ! grep -q "^country" "$T/out" || bad "says a country"
: >"$LOG"; asks own "Other" otherpass1; ! grep -q "^iw" "$LOG" || bad "the radio's country, and none was asked for"
echo "options cfg80211 ieee80211_regdom=SE" >"$reg"; rm "$T/no-own"
touch "$T/wrong-password"; asks "join SE" "Norrvik Arena" wrong1234; [ -e "$new" ] || bad "a wrong password is no choice"; rm "$T/wrong-password"
: >"$LOG"; asks "own NO" "OV DJ" newpass99; says "done"; says "iw reg set NO" "$LOG"; same "$(cat "$reg")" "options cfg80211 ieee80211_regdom=NO"; [ ! -e "$new" ] || bad "still as it came"
asks state '' ''; says "country NO"
touch "$new"; asks "join SE" "Norrvik Arena" arena1234; says "done"; says "regdom=SE" "$reg"; [ ! -e "$new" ] || bad "still as it came on the venue's"
for wrong in Sweden se 'S;'; do asks "own $wrong" "OV DJ" newpass99; [[ $(cat "$T/out") == "no "* ]] || bad "taken as a country: $wrong"; done
asks own "" ""; says "done"
ok "as it came until its network is chosen, and the country with it"
# the first passwords that are guessed are not for its own network; the venue's is what it is (#668)
asks own "Rink" password1; same "$(cat "$T/out")" "no common"; same "$(nm "$own" ssid)" "OV DJ"
asks join "Norrvik Arena" password1; says "done"; asks own "" ""; says "done"
echo 'read -r p; echo "$p: error loading dictionary"' >"$T/bin/cracklib-check.none"; sed -i '1s/^/#!\/bin\/sh\n/' "$T/bin/cracklib-check.none"; chmod +x "$T/bin/cracklib-check.none"
mv "$T/bin/cracklib-check" "$T/bin/cracklib-check.on"; mv "$T/bin/cracklib-check.none" "$T/bin/cracklib-check"
asks own "OV DJ" newpass99; says "done"; mv "$T/bin/cracklib-check.on" "$T/bin/cracklib-check"
ok "a password that everybody guesses first is refused, and none is without the list of them"
for wrong in "own|a;b|12345678" "own|Name|short" "join|Name|short" "join||12345678" "reboot||"; do
    IFS='|' read -r a b c <<<"$wrong"; asks "$a" "$b" "$c"; [[ $(cat "$T/out") == "no "* ]] || bad "taken: $wrong"
done
! grep -q 'arena1234\|newpass99\|otherpass1' "$LOG" "$T/journal" || bad "a password on a command line or in the journal"
! grep -q open_network "$home/.config/ovdj/default.toml" || bad "the kit's own Wi-Fi lets screens in without a PIN"
ok "the server's questions: the state, a scan, and each change with what came of it"

# the headphones are the desks' (#773)
setup=$home/.config/ovdj/default.toml; heard=$T/root/etc/ovdj-kit/headphones-once
desks() { python3 - "$1" <<'P'
import sys, tomllib
print(tomllib.load(open(sys.argv[1], "rb")).get("pfl", {}).get("outputs"))
P
}
same "$(desks "$setup")" "[{'network': 'desks'}]"; [ -e "$heard" ] || bad "a new kit does not know that it has had them"
cp "$setup" "$T/setup"
# whoever takes them out is rid of them
sed -i '/^\[pfl\]/,$d' "$setup"; kit start || bad "start"; same "$(desks "$setup")" None
# a kit from an older version, also with a setup that somebody has changed: only this comes
printf '%s' "$(sed '/^# the headphones/,$d' "$T/setup")" >"$setup"; echo ' # mine' >>"$setup"; cp "$setup" "$T/was"; rm "$heard"; kit start || bad "start"
same "$(desks "$setup")" "[{'network': 'desks'}]"
same "$(head -n "$(wc -l <"$T/was")" "$setup")" "$(cat "$T/was")"
# the setup itself wrote this line until #589: it is not about headphones
{ sed '/^# the headphones/,$d' "$T/setup" | sed '/^\[ovcp\]/a open_network = "10.42.0.1/24"'; } >"$setup"; says "open_network" "$setup"; rm "$heard"; touch "$T/root/etc/ovdj-kit/headphones"; kit start || bad "start"
same "$(desks "$setup")" "[{'network': 'desks'}]"
cp "$setup" "$T/once"; kit start || bad "start"; cmp "$setup" "$T/once"
# headphones, or desks, of somebody's own stay as they are
for theirs in '[pfl]\noutputs = [{ name = "jack" }]' '[[channel]]\nid = 3\noutputs = [{ network = "desks" }]'; do
    { sed '/^# the headphones/,$d' "$T/setup"; echo -e "$theirs"; } >"$setup"; cp "$setup" "$T/was"; rm "$heard"
    kit start || bad "start"; cmp "$setup" "$T/was"
done
cp "$T/setup" "$setup"
ok "what is listened to goes to the desks, on a kit from an older version too, and never over a choice of somebody's own"

kit sound; says "USB card"
refused "no output" sound nothing
kit sound alsa_output.usb-card.analog-stereo || bad "sound"
same "$(grep -c 'output = "alsa_output.usb-card.analog-stereo"' "$home/.config/ovdj/default.toml")" 2
ok "the sound output is chosen"

# how loud the sound card is (#736)
level=$T/root/etc/ovdj-kit/level; wp=$T/root/etc/wireplumber/wireplumber.conf.d/70-ovdj-level.conf
[ ! -e "$level" ] || bad "a level that nobody chose"
kit level; same "$(cat "$T/out")" line-10
says "default-sink-volume = $(python3 "$here/level.py" volume line-10)" "$wp"; says "restore-routes = false" "$wp"
: >"$LOG"; asks "level headphones" '' ''; same "$(cat "$T/out")" ok
low=$(python3 "$here/level.py" volume headphones)
says "level.py set $low" "$LOG"; same "$(cat "$level")" headphones; says "default-sink-volume = $low" "$wp"
# it holds at the next start, with the numbers that this version has
rm "$wp"; kit start || bad "start"; says "default-sink-volume = $low" "$wp"
# an older version wrote full volume where it wins
printf 'wireplumber.settings = {\n  device.routes.default-sink-volume = 1.0\n}\n' >>"$mine"; kit start || bad "start"
! grep -q default-sink-volume "$mine" || bad "full volume at the next start"; says "priority.session = 3000" "$mine"
for wrong in full "" "mic x" "line"; do asks "level $wrong" '' ''; [[ $(cat "$T/out") == "no "* ]] || bad "taken as a level: $wrong"; done
same "$(cat "$level")" headphones
# a card that does not take it: nobody is told that it did
cp "$T/bin/runuser" "$T/runuser"; printf '#!/bin/sh\nexit 1\n' >"$T/bin/runuser"
asks "level line+4" '' ''; [[ $(cat "$T/out") == "no "* ]] || bad "a level that the card did not take"
same "$(cat "$level")" headphones; says "default-sink-volume = $low" "$wp"; cp "$T/runuser" "$T/bin/runuser"
kit level line+4 || bad "level"; same "$(cat "$level")" line+4
refused "ovdj-kit level" level full
: >"$LOG"; kit level tone || bad "tone"; says "level.py tone" "$LOG"
ok "the output level is chosen, holds at the next start, and is not said to be what it is not"

kit load --seconds 5 || bad "load"
says "load.py --songs $share/music --output alsa_output.usb-card.analog-stereo --seconds 5" "$LOG"
ok "the load is measured on the kit's output"

printf '#!/bin/sh\necho "ovdj-update $*" >>"$LOG"; echo "${2:-release}"\n' >"$T/fake-update"; chmod +x "$T/fake-update"
export OVDJ_UPDATE=$T/fake-update
kit updates || bad "updates"; says "releases only"
kit updates nightly || bad "updates nightly"; says "ovdj-update follow nightly" "$LOG"; says "also nightly"
refused "ovdj-kit updates" updates weekly
OVDJ_UPDATE=$T/none refused "with dnf" updates
ok "which updates the kit takes"

printf '#!/bin/sh\necho "ovdj-update $*" >>"$LOG"; case ${2:-} in bad) echo "no key" >&2; exit 1 ;; my.pem) echo MCow ;; *) echo none ;; esac\n' >"$T/fake-update"
kit key || bad "key"; says "own updates only"
kit key my.pem || bad "key my.pem"; says "ovdj-update own my.pem" "$LOG"; says "this key too: MCow"
refused "no key" key bad
refused "ovdj-kit key" key a b
OVDJ_UPDATE=$T/none refused "with dnf" key
ok "a key of one's own beside ours"

cat >"$T/fake-update" <<'F'
#!/bin/sh
echo "ovdj-update $*" >>"$LOG"
[ "$1" = take ] || exit 0
[ "$(cat)" = "an update" ] || { echo "ovdj-update: no: signature" >&2; exit 1; }
F
printf 'update-take\n\n\nan update' | kit answer || bad "an update sent"
same "$(tr '\n' '|' <"$T/out")" "ok|done|"; says "ovdj-update take -" "$LOG"
printf 'update-take\n\n\nanother' | kit answer || bad "a bad one sent"; says "no signature"
asks update-later '' ''; same "$(cat "$T/out")" ok; same "$(tail -2 "$LOG" | cut -d' ' -f1-2 | tr '\n' '|')" "systemctl stop|ovdj-update later|"
ok "an update from a screen, and not now"

kit remove || bad "remove"
[ ! -e "$own" ] && [ ! -e "$T/root/etc/sysctl.d/60-ovdj-kit.conf" ] && [ -e "$home/Music/goals/red-light.flac" ] && [ ! -e "$wp" ] || bad "remove"
same "$(tail -1 "$LOG")" "firewall-cmd -q --set-default-zone=public"; ! grep -q "publish-a" "$avahi" || bad "avahi's file"
ok "removed again, and the songs stay"

if command -v firewall-offline-cmd >/dev/null && [ "$(/usr/bin/id -u)" = 0 ]; then
    cp "$here/ovdj.xml" "$here/ovdj-cable.xml" /etc/firewalld/zones/; firewall-offline-cmd --check-config >/dev/null; ok "firewalld takes the zones"
fi
# the image's first start (image/files): what is on the SD card decides, and a mistake there never leaves a kit without a network
card=$T/card; mkdir -p "$card"
cat >"$T/fake-kit" <<'K'
#!/bin/bash
echo "kit $*" >>"$LOG"
case "$*" in *short*) echo "ovdj-kit: a Wi-Fi password has 8 to 63 characters" >&2; exit 1 ;; label) echo "Wi-Fi:     Rink"; echo "Password:  secret-word" ;; setup*) echo "- OV DJ starts by itself"; echo "Password:  secret-word" ;; esac
K
chmod +x "$T/fake-kit"
first() { rm -f "$T/ready"; OVDJ_CARD=$card OVDJ_READY=$T/ready OVDJ_KIT=$T/fake-kit "$here/image/files/usr/libexec/ovdj/ovdj-kit-first-start" >"$T/out" 2>&1; }
printf '\357\273\277country = NO\r\nname =  Rink 2 \r\npassword = with = sign\r\n' >"$card/ovdj-kit.txt"
first || bad "the first start"
says "kit setup --country NO --name Rink 2 --password with = sign" "$LOG"
[ -e "$T/ready" ] || bad "not marked as set up"
says "the one you chose" "$card/ovdj-label.txt"
if grep -q 'secret-word\|with = sign' "$card/"*; then bad "the Wi-Fi's password is left on the card"; fi
if grep -q secret-word "$T/out"; then bad "the password is in the journal"; fi
[ ! -e "$card/ovdj-kit-problem.txt" ] || bad "a problem without one"
printf 'country = SE\nname = Rink\npassword = short\n' >"$card/ovdj-kit.txt"
first || bad "the first start with a mistake"
says "8 to 63 characters" "$card/ovdj-kit-problem.txt"
same "$(grep '^kit setup' "$LOG" | tail -1)" "kit setup --country SE --name OV DJ"
cp "$here/image/ovdj-kit.txt" "$card/"; first || bad "the first start with the card's own file"
same "$(grep '^kit setup' "$LOG" | tail -1)" "kit setup --country SE --name OV DJ"
! grep -q '^kit updates' "$LOG" || bad "the card's own file asks for nightly builds"
[ ! -e "$card/ovdj-kit-problem.txt" ] || bad "the old problem is still there"
same "$(tr -d '\r' <"$card/ovdj-kit.txt")" "$(cat "$here/image/ovdj-kit.txt")"
# one that the kit made is on the label until a screen has paired, and the next start takes it away (#667)
later() { OVDJ_CARD=$card OVDJ_READY=$T/ready OVDJ_SCREENS=$T/screens.json "$here/image/files/usr/libexec/ovdj/ovdj-kit-first-start" later >"$T/out" 2>&1; }
says "secret-word" "$card/ovdj-label.txt"
echo '{"version":1,"screens":[]}' >"$T/screens.json"; later || bad "a start before a screen has paired"
says "secret-word" "$card/ovdj-label.txt"
# as an older version left it: a password in ovdj-kit.txt too
printf 'name = Rink\r\npassword = hejhej123\r\n' >"$card/ovdj-kit.txt"
echo '{"version":1,"screens":[{"name":"Tablet"}]}' >"$T/screens.json"; : >"$LOG"; later || bad "a start after a screen has paired"
if grep -q 'secret-word\|hejhej123' "$card/"* "$T/out"; then bad "a password is left on the card"; fi
says "Setup > Network" "$card/ovdj-label.txt"; says "Wi-Fi:     Rink" "$card/ovdj-label.txt"; says "name = Rink" "$card/ovdj-kit.txt"
[ ! -s "$LOG" ] || bad "a later start sets the kit up again: $(cat "$LOG")"
echo "password = mine" >"$card/ovdj-kit.txt"; later || bad "a start after that"
says "mine" "$card/ovdj-kit.txt"   # once
rm "$T/no-password-on-card" "$T/screens.json"
ok "no Wi-Fi password stays on the card"
! grep -q 'useradd.*admin' "$LOG" || bad "a user admin that nobody asked for"
printf 'name = Rink\r\nadmin = look-after-it\r\nupdates = nightly\r\n' >"$card/ovdj-kit.txt"; first || bad "the first start with an admin"
says "useradd --create-home --groups wheel" "$LOG"; says "systemctl enable --now sshd.service" "$LOG"
if grep -q look-after-it "$card/ovdj-kit.txt" "$T/out"; then bad "the admin's password is left behind"; fi
says "name = Rink" "$card/ovdj-kit.txt"; says "kit updates nightly" "$LOG"
ok "the image's first start reads the card, and a mistake there is told and passed over"

# which disk is the card: a USB stick with a FAT partition comes before it in the list (#888). Here a partition is a folder in $T/dev
mkdir -p "$T/dev/sda1" "$T/dev/mmcblk0p2" "$T/plain"
cat >"$T/plain/lsblk" <<'K'
#!/bin/sh
efi=c12a7328-f81f-11d2-ba4b-00a0c93ec93b
case "$*" in
    "-ndo PKNAME /dev/mmcblk0p4") echo mmcblk0 ;;
    "-rno PATH,PARTTYPE") printf '/dev/sda\n/dev/sda1 0xc\n/dev/mmcblk0\n/dev/mmcblk0p2 %s\n/dev/mmcblk0p4 0fc63daf\n' $efi ;;
    "-rno PATH,PARTTYPE /dev/mmcblk0") printf '/dev/mmcblk0\n/dev/mmcblk0p2 %s\n/dev/mmcblk0p4 0fc63daf\n' $efi ;;
    *) exit 1 ;;
esac
K
printf '#!/bin/sh\n[ "$*" = "-nvo SOURCE /sysroot" ] && echo /dev/mmcblk0p4\n' >"$T/plain/findmnt"
printf '#!/bin/sh\n[ ! -e "$T/no-mount" ] && rmdir "$4" && ln -s "$T$3" "$4"\n' >"$T/plain/mount"
printf '#!/bin/sh\n[ -L "$1" ] && rm "$1" && mkdir "$1"\n' >"$T/plain/umount"
chmod +x "$T/plain/"*
with_stick() { PATH=$T/plain:$PATH OVDJ_READY=$T/ready OVDJ_KIT=$T/fake-kit OVDJ_SCREENS=$T/screens.json "$here/image/files/usr/libexec/ovdj/ovdj-kit-first-start" "$@" >"$T/out" 2>&1; }
stick=$T/dev/sda1 card=$T/dev/mmcblk0p2
echo mine >"$stick/song.mp3"; printf 'name = Norrvik\nadmin = look-after-it\n' >"$card/ovdj-kit.txt"
rm -f "$T/ready"; : >"$LOG"; with_stick || bad "the first start with a stick in"
says "kit setup --country SE --name Norrvik" "$LOG"; says "useradd --create-home --groups wheel" "$LOG"
says "secret-word" "$card/ovdj-label.txt"; if grep -q look-after-it "$card/"*; then bad "the admin's password is left on the card"; fi
same "$(ls -A "$stick")" song.mp3
# an older version looked on the stick, and said that the card was clean
touch "$T/card-clean"; echo '{"version":1,"screens":[{"name":"Tablet"}]}' >"$T/screens.json"
# a card that cannot be read, or without its files, is not said to be clean
touch "$T/no-mount"; if with_stick later; then bad "clean without a look at the card"; fi; rm "$T/no-mount"
mv "$card" "$card.full"; mkdir "$card"; if with_stick later; then bad "clean without a file to look at"; fi; rmdir "$card"; mv "$card.full" "$card"
[ ! -e "$T/no-password-on-card" ] || bad "the card is marked as clean"
with_stick later || bad "a start after a device has paired, with a stick in"
if grep -q secret-word "$card/"*; then bad "the Wi-Fi's password is left on the card"; fi
[ -e "$T/no-password-on-card" ] && [ ! -e "$T/card-clean" ] || bad "not marked as clean"
same "$(ls -A "$stick")" song.mp3
card=$T/card; rm "$T/no-password-on-card" "$T/screens.json"
ok "the card is the one that the system runs from, and not a USB stick"

# any program may have saved the file, and a phone writes a capital letter first (#521 to #523)
for how in UTF-8 WINDOWS-1252 UTF-16 UTF-16LE UTF-16BE; do
    printf 'Country = NO\r\nName = Båset\r\nPASSWORD = hejhej123\r\nAdmin = lösenord99\r\n' | iconv -f UTF-8 -t $how >"$card/ovdj-kit.txt"
    : >"$LOG"; first || bad "the first start with $how"
    says "kit setup --country NO --name Båset --password hejhej123" "$LOG"; says "useradd --create-home --groups wheel" "$LOG"
    [ ! -e "$card/ovdj-kit-problem.txt" ] || bad "a problem with $how"
    if tr -d '\0' <"$card/ovdj-kit.txt" | LC_ALL=C grep -q 'senord99'; then bad "the admin's password is left behind in $how"; fi
    if tr -d '\0' <"$card/ovdj-kit.txt" | grep -q hejhej123; then bad "the Wi-Fi's password is left behind in $how"; fi
    says "Name = Båset" "$card/ovdj-kit.txt"
done
ok "the card's file is read as UTF-8, UTF-16 or from an older Windows, and the admin's password is wiped from each"
# whatever the password is made of, and however the line is written (#539); what is not the admin's stays
printf 'name = Admin Arena\n# admin is a word here too\nadmin = !#%%&/()=?!\n' >"$card/ovdj-kit.txt"; : >"$LOG"; first || bad "the first start with a password of signs"
grep -q 'useradd.*admin' "$LOG" || bad "no user admin with a password of signs"
[ "$(tr -d '\r' <"$card/ovdj-kit.txt")" = $'name = Admin Arena\n# admin is a word here too\nadmin =' ] || bad "a password of signs: $(cat "$card/ovdj-kit.txt")"
for line in '- admin = senord99' '"admin" = senord99' 'adminpassword = senord99' $'\u00a0admin = senord99' 'Admin; senord99' '#admin = senord99' $'\radmin = senord99\rcountry = SE'; do
    # the last is a whole file with an old Mac's ends of line
    [[ $line == $'\r'* ]] || line=$'\n'$line
    printf 'name = Rink%s' "$line" >"$card/ovdj-kit.txt"
    first || bad "the first start with $line"
    if grep -q senord99 "$card/ovdj-kit.txt" "$card/ovdj-kit-problem.txt" 2>/dev/null; then bad "a password is left behind: $line"; fi
    grep -q '^name = Rink' "$card/ovdj-kit.txt" || bad "the name is gone with $line"
done
ok "the admin's password is wiped whatever it is made of, and where the line is not understood"
printf 'name = Rink\n\nnamn = Arena\nadmin: hemligt99\n# a note\n' >"$card/ovdj-kit.txt"; : >"$LOG"; first || bad "the first start with odd lines"
says "line 3, 4" "$card/ovdj-kit-problem.txt"; says "kit setup --country SE --name Rink" "$LOG"
if grep -q hemligt99 "$card/"* "$T/out"; then bad "the password of a line that was not understood is left"; fi
says "namn = Arena" "$card/ovdj-kit.txt"; says "# a note" "$card/ovdj-kit.txt"
ok "a line that is not understood is told of by its number"

# to empty it (#666): only a kit from the card image, and only with the word
refused "not made from OV DJ's SD card" empty
printf '#!/bin/sh\n' >"$T/ovdj-empty"; chmod +x "$T/ovdj-empty"; export OVDJ_EMPTY=$T/ovdj-empty; : >"$LOG"
refused "nothing is deleted" empty </dev/null
refused "nothing is deleted" empty <<<yes
! grep -q ovdj-empty "$LOG" || bad "it is emptied without the word"
kit empty <<<EMPTY || bad "empty"
says "systemctl start --no-block ovdj-empty.service" "$LOG"
ok "a kit is emptied by whoever writes EMPTY, and not by mistake"

# the logins are reset (#926): only with the word; what lets somebody in goes, and all else stays
: >"$LOG"; refused "nothing is reset" reset-logins </dev/null
refused "nothing is reset" reset-logins <<<reset
! grep -q ovdj-kit-reset "$LOG" || bad "the logins are reset without the word"
kit reset-logins <<<RESET || bad "reset-logins"
says "systemctl start ovdj-kit-reset.service" "$LOG"
# the same words as on the display, when it goes wrong
echo failed >"$T/reset-ends"; refused "the logins are not reset" reset-logins <<<RESET
echo notall >"$T/reset-ends"; refused "nobody gets in by the old logins" reset-logins <<<RESET; rm "$T/reset-ends"
data=$home/.local/share/ovdj; became=$T/root/run/ovdj-reset
logins="ovcp-screens.json ovcp-screens.json.bak ovcp-screens.json.tmp rcp-screens.json spotify/web-login.json spotify/kept-login.json"
stays="session.json gametypes/own.json spotify/client-id box-key.pem"
filled() { mkdir -p "$data/gametypes" "$data/spotify"; /usr/bin/rm -f "$data"/*-screens.json*; for f in $logins $stays; do echo "what $f has" >"$data/$f"; done; }
kept() { for f in $stays; do same "$(cat "$data/$f")" "what $f has"; done; }
none() { for f in $logins ovcp-screens.json.gone; do [ ! -e "$data/$f" ] || bad "$f is left"; done; }
etc() { (cd "$T/root/etc"; find . -type f -exec md5sum {} + | sort); }
filled; before=$(etc); : >"$LOG"; kit reset-now || bad "reset-now"
none; kept; same "$(cat "$became")" "done"; same "$(etc)" "$before"
same "$(grep -o 'systemctl --user [a-z]* ovdj-engine.service' "$LOG" | tr '\n' '|')" "systemctl --user stop ovdj-engine.service|systemctl --user start ovdj-engine.service|"
kit reset-now || bad "a reset where there are no logins"; same "$(cat "$became")" "done"
# an engine that does not stop would write them again: nothing is touched, and it is said
filled; touch "$T/no-stop"; refused "the logins are not reset" reset-now; /usr/bin/rm "$T/no-stop"
for f in $logins; do same "$(cat "$data/$f")" "what $f has"; done; same "$(cat "$became")" failed
# the one step that counts is taken, and something after it fails: not that they are as before
filled; /usr/bin/rm "$data/spotify/kept-login.json"; mkdir "$data/spotify/kept-login.json"; refused "nobody gets in by the old logins" reset-now
same "$(cat "$became")" notall; [ ! -e "$data/ovcp-screens.json" ] || bad "the old logins are there"; kept; rmdir "$data/spotify/kept-login.json"
ok "the logins are reset by whoever writes RESET; the songs, the sessions and the network stay"

# with the power gone before step 1, 2, 3 …: the engine finds all of the old logins or none, and nothing that brings them back later
step=0; olds=0; news=0
while true; do
    step=$((step + 1)); filled; echo $step >"$T/cut"
    setsid -w "$here/ovdj-kit" reset-now >"$T/out" 2>&1 || true
    gone=$(cat "$T/cut"); /usr/bin/rm -f "$T/cut"; kept
    if [ -e "$data/ovcp-screens.json" ]; then
        same "$(cat "$data/ovcp-screens.json")" "what ovcp-screens.json has"; olds=$((olds + 1))
    else
        for f in ovcp-screens.json.bak rcp-screens.json; do [ ! -e "$data/$f" ] || bad "a power cut before step $step leaves $f, and with it the old logins"; done
        news=$((news + 1))
    fi
    if [ "$gone" -gt 0 ]; then break; fi
done
[ $olds -ge 3 ] && [ $news -ge 3 ] || bad "the power was cut $olds times before and $news times after"
kit reset-now || bad "a reset after one that was cut"; none; kept
ok "a power cut at any step of it ($((step - 1))) leaves all of the old logins or none"

# greenboot's question at every start: does the engine answer?
health() { OVDJ_READY=$T/ready OVDJ_KIT_PORT=$1 OVDJ_CHECK_SECONDS=2 "$here/image/files/usr/lib/greenboot/check/required.d/50_ovdj_engine.sh" >"$T/out" 2>&1; }
if health 5994; then bad "an engine that is not there answers"; fi
rm "$T/ready"; health 5994 || bad "a kit that is not set up fails"
touch "$T/ready"
server2=; "$engine" --config "$home/.config/ovdj/default.toml" --media "$home/Music" --data "$T/data2" --listen 127.0.0.1:5995 --ws 127.0.0.1:5996 >"$T/server2" 2>&1 & server2=$!
OVDJ_READY=$T/ready OVDJ_KIT_PORT=5995 OVDJ_CHECK_SECONDS=20 "$here/image/files/usr/lib/greenboot/check/required.d/50_ovdj_engine.sh" >"$T/out" 2>&1 || bad "the engine answers, and the check does not hear it"
kill $server2
ok "the check at a start asks the engine"

# the box (#532)
rm -rf "$T/root/run/NetworkManager"; : >"$LOG"
"$here/hardware/ovdj-kit-wifi"; "$here/hardware/ovdj-kit-wifi"
says "match-device=driver:brcmfmac" "$T/root/run/NetworkManager/conf.d/60-ovdj-kit.conf"
same "$(grep -c "try-restart NetworkManager" "$LOG")" 1
if [ -x /usr/sbin/NetworkManager ] && [ -x /usr/bin/nmcli ]; then
    /usr/sbin/NetworkManager --config-dir="$T/root/run/NetworkManager/conf.d" --print-config >"$T/out" 2>&1 || bad "NetworkManager does not read it"
    says "managed=0"
fi
ok "with the USB Wi-Fi there, the Pi's own is left alone"
python3 "$here/test_panel.py" >"$T/out" 2>&1 || { grep -A25 -E "^(FAIL|ERROR):" "$T/out" >&2; bad "the display and the lamp"; }
ok "the display and the lamp"
echo "$n tests passed"
