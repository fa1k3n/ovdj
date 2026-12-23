# Puckspin: the RCP server with its web screen and the desktop client (which drives the Stream Deck) in one package.
# On aarch64 (a Raspberry Pi, #146) only the box is built: the package ovdj, the server and its web screen without the desk.
# Build: packaging/build-rpm.sh (in a container of the Fedora release to build for).
%ifarch aarch64
%bcond desk 0
%else
%bcond desk 1
%endif
%global debug_package %{nil}
# ovdj, the RCP server, with what a real install needs: the network edges, sound, the media folder,
# following OVR and Spotify
%global rcp_features server,sound,media,ovr,spotify

Name:           puckspin
Version:        0.1.0
Release:        %{?nightly:0.%{nightly}}%{!?nightly:1}%{?dist}
Summary:        Music for hockey games: the OV DJ server, its web screen and the Puckspin desk
# the program GPL-3.0-only; the Antonio font OFL-1.1 (reserved name), the web screen's Barlow font OFL-1.1
License:        GPL-3.0-only AND OFL-1.1-RFN AND OFL-1.1
URL:            https://github.com/fa1k3n/ovdj
Source0:        %{name}-%{version}.tar.gz
# the package was called rinkdj before (#136)
Obsoletes:      rinkdj < 0.2
Provides:       rinkdj = %{version}-%{release}
# the box is in here too
Provides:       ovdj = %{version}-%{release}
# libopus, built into both programs from the source in the crate opusic-sys
Provides:       bundled(opus) = 1.6
# in the server, from stretch/signalsmith (MIT)
Provides:       bundled(signalsmith-stretch) = 1.3.1

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc-c++
BuildRequires:  cmake
BuildRequires:  alsa-lib-devel
BuildRequires:  pkgconfig
%if %{with desk}
BuildRequires:  ninja-build
# the Stream Deck, driven by the desktop client: hidapi (hidraw)
BuildRequires:  hidapi-devel
BuildRequires:  qt6-qtbase-devel
BuildRequires:  qt6-qtdeclarative-devel
BuildRequires:  desktop-file-utils
%else
# the kit's sample songs are made in the build (packaging/kit/samples.py)
BuildRequires:  python3-numpy
BuildRequires:  flac
%endif
BuildRequires:  systemd-rpm-macros
Requires:       hidapi
# the Stream Deck's Solarized keys are drawn in Noto Sans
Recommends:     google-noto-sans-vf-fonts
# Spotify plays through its web player in Firefox, tapped into the mix with pactl and parec, which talk to
# PipeWire through its PulseAudio server. Recommends, not Requires: without them only local files play.
Recommends:     firefox
Recommends:     pulseaudio-utils
Recommends:     pipewire-pulseaudio

%description
Puckspin plays the music at hockey games: goal songs for the home and away
teams, break music, sound effects and start and end points for every song.
OV DJ (the server, ovdj) is the box at the venue that plays the music into
the venue's sound system and serves every screen over RCP; this package holds it with its web screen, as the user service
ovdj (not enabled by default), and Puckspin, the desk (Qt),
which also drives a Stream Deck.

%if %{without desk}
%package -n ovdj
Summary:        Music for hockey games: the OV DJ server and its web screen
# the program GPL-3.0-only; the web screen's Barlow font OFL-1.1
License:        GPL-3.0-only AND OFL-1.1
# every sound goes through PipeWire's PulseAudio server; a small install (Fedora Server, Minimal) has none.
# No Firefox: it has no Widevine on ARM, so Spotify does not play there.
Recommends:     pipewire-pulseaudio
Recommends:     wireplumber

%description -n ovdj
OV DJ is the box at the venue that plays the music at hockey games into the
venue's sound system and serves every screen over RCP. This package holds the
server (ovdj) with its web screen, as the user service ovdj (not enabled by
default). The desk, Puckspin, runs on another computer.

%package -n ovdj-kit
Summary:        Makes a Raspberry Pi a portable OV DJ kit
BuildArch:      noarch
Requires:       ovdj = %{version}-%{release}
# its own Wi-Fi with addresses for the phones, and the name ovdj.local
Requires:       NetworkManager-wifi
Requires:       dnsmasq
Requires:       avahi
Requires:       iw
Requires:       pipewire-pulseaudio
Requires:       wireplumber

%description -n ovdj-kit
A portable OV DJ to lend to others: a Raspberry Pi that starts OV DJ by itself,
with its own Wi-Fi and a game with sample songs. Installing this changes
nothing yet: "sudo ovdj-kit setup" makes the computer a kit.
%endif

%prep
%autosetup
# two README.md would land on the same path in the doc folder
cp clients/qt/README.md README-desktop.md
cp rcp/README.md README-rcp.md
cp clients/rcp-web/fonts/OFL.txt OFL-Barlow.txt
cp stretch/signalsmith/LICENSE.txt LICENSE-signalsmith-stretch.txt
cp stretch/signalsmith/signalsmith-linear/LICENSE.txt LICENSE-signalsmith-linear.txt

%build
# the RCP server
cargo build --release --locked -p ovdj --features %{rcp_features}
%if %{with desk}
%cmake -S clients/qt -G Ninja -DBUILD_TESTING=ON
%cmake_build
%else
packaging/kit/samples.py kit
%endif

%check
cargo test --release --locked --workspace
cargo test --release --locked -p ovdj --features %{rcp_features}
%if %{with desk}
cd %{__cmake_builddir}
QT_QPA_PLATFORM=offscreen ctest -L unit --output-on-failure
%else
packaging/kit/test.sh target/release/ovdj kit
%endif

%install
install -Dm755 target/release/ovdj %{buildroot}%{_bindir}/ovdj
# the RCP web screen, without its development tools (dev/: the fake server and the tests)
mkdir -p %{buildroot}%{_datadir}/ovdj/rcp-web
cp -a clients/rcp-web/. %{buildroot}%{_datadir}/ovdj/rcp-web/
rm -rf %{buildroot}%{_datadir}/ovdj/rcp-web/dev
install -Dm644 rcp/default.example.toml %{buildroot}%{_datadir}/ovdj/default.toml
# the game types (#49): the standard one and the examples, for every screen (the web screen has them in gametypes/ too)
mkdir -p %{buildroot}%{_datadir}/ovdj/gametypes
install -m644 clients/rcp-web/gametypes/*.json %{buildroot}%{_datadir}/ovdj/gametypes/
install -Dm755 packaging/ovdj-start %{buildroot}%{_libexecdir}/ovdj/ovdj-start
sed -i 's|/usr/share/ovdj/|%{_datadir}/ovdj/|' %{buildroot}%{_libexecdir}/ovdj/ovdj-start
install -Dm644 packaging/ovdj.service %{buildroot}%{_userunitdir}/ovdj.service
sed -i 's|^ExecStart=.*|ExecStart=%{_libexecdir}/ovdj/ovdj-start|' %{buildroot}%{_userunitdir}/ovdj.service
%if %{with desk}
%cmake_install
install -Dm644 packaging/puckspin.desktop %{buildroot}%{_datadir}/applications/puckspin.desktop
install -Dm644 assets/puckspin.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/puckspin.svg
install -Dm644 assets/puckspin-256.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/puckspin.png
install -Dm644 assets/puckspin-64.png %{buildroot}%{_datadir}/icons/hicolor/64x64/apps/puckspin.png
install -Dm644 packaging/60-puckspin-streamdeck.rules %{buildroot}%{_udevrulesdir}/60-puckspin-streamdeck.rules
desktop-file-validate %{buildroot}%{_datadir}/applications/puckspin.desktop
%else
mkdir -p %{buildroot}%{_datadir}/ovdj/kit
cp -r kit/. %{buildroot}%{_datadir}/ovdj/kit/
install -Dm755 packaging/kit/ovdj-kit %{buildroot}%{_bindir}/ovdj-kit
install -Dm644 packaging/kit/ovdj.xml %{buildroot}%{_prefix}/lib/firewalld/zones/ovdj.xml
install -Dm644 -t %{buildroot}%{_unitdir} packaging/kit/ovdj-kit.socket packaging/kit/ovdj-kit@.service
%endif

%if %{with desk}
%files
%license clients/qt/fonts/OFL.txt
%doc README-desktop.md
%{_bindir}/puckspin
%{_datadir}/applications/puckspin.desktop
%{_datadir}/icons/hicolor/*/apps/puckspin.*
%{_udevrulesdir}/60-puckspin-streamdeck.rules
%else
%files -n ovdj-kit
%license LICENSE
%doc packaging/kit/GUIDE.md
%{_bindir}/ovdj-kit
%{_unitdir}/ovdj-kit.socket
%{_unitdir}/ovdj-kit@.service
%{_datadir}/ovdj/kit/
%{_prefix}/lib/firewalld/zones/ovdj.xml

%files -n ovdj
%exclude %{_datadir}/ovdj/kit
%endif
# the box
%license LICENSE OFL-Barlow.txt LICENSE-signalsmith-stretch.txt LICENSE-signalsmith-linear.txt
%doc README.md README-rcp.md
%{_bindir}/ovdj
%{_libexecdir}/ovdj/
%{_datadir}/ovdj/
%{_userunitdir}/ovdj.service

%changelog
* Tue Dec 22 2026 Puckspin <noreply@users.noreply.github.com> - 0.1.0-3
- On aarch64 the box alone, as the package ovdj (#146), and the portable kit, ovdj-kit (#147)

* Tue Dec 22 2026 Puckspin <noreply@users.noreply.github.com> - 0.1.0-2
- RinkDJ is now Puckspin (the desk, puckspin) and OV DJ (the server, ovdj) (#136)

* Mon Dec 21 2026 Puckspin <noreply@users.noreply.github.com> - 0.1.0-1
- The Stream Deck is driven by puckspin itself (#81): no rinkdj-deck any more

* Mon Dec 21 2026 Puckspin <noreply@users.noreply.github.com> - 0.1.0-1
- The old engine (rinkdj-engine), its service and the old web client are gone: ovdj serves every screen

* Sun Dec 20 2026 Puckspin <noreply@users.noreply.github.com> - 0.1.0-1
- The RCP server ovdj, its web screen and the user service ovdj (not enabled)
- Game types in /usr/share/ovdj/gametypes: standard, a normal match, F10 poolspel

* Sat Dec 19 2026 Puckspin <noreply@users.noreply.github.com> - 0.1.0-1
- First package: engine, desktop client, web client
