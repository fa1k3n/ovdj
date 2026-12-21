# RinkDJ: the RCP server with its web screen, the desktop client and its Stream Deck helper in one package.
# Build: packaging/build-rpm.sh (in a container of the Fedora release to build for).
%global debug_package %{nil}
# rinkdj-rcp, the RCP server, with what a real install needs: the network edges, sound, the media folder,
# following OVR and Spotify
%global rcp_features server,sound,media,ovr,spotify

Name:           rinkdj
Version:        0.1.0
Release:        %{?nightly:0.%{nightly}}%{!?nightly:1}%{?dist}
Summary:        Music for hockey games: RCP server, web screen and desktop controller
# the program GPL-3.0-only; the Antonio font OFL-1.1 (reserved name), the web screen's Barlow font OFL-1.1
License:        GPL-3.0-only AND OFL-1.1-RFN AND OFL-1.1
URL:            https://github.com/fa1k3n/rinkdj
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc-c++
BuildRequires:  cmake
BuildRequires:  ninja-build
BuildRequires:  alsa-lib-devel
# the Stream Deck: hidapi (built in, hidraw) needs libudev
BuildRequires:  systemd-devel
BuildRequires:  pkgconfig
BuildRequires:  qt6-qtbase-devel
BuildRequires:  qt6-qtdeclarative-devel
BuildRequires:  qt6-qtwebsockets-devel
BuildRequires:  desktop-file-utils
BuildRequires:  systemd-rpm-macros
# the Stream Deck's Solarized keys are drawn in Noto Sans
Recommends:     google-noto-sans-vf-fonts
# Spotify plays through its web player in Firefox, tapped into the mix with pactl and parec, which talk to
# PipeWire through its PulseAudio server. Recommends, not Requires: without them only local files play.
Recommends:     firefox
Recommends:     pulseaudio-utils
Recommends:     pipewire-pulseaudio

%description
RinkDJ plays the music at hockey games: goal songs for the home and away
teams, break music, sound effects and start and end points for every song.
The RCP server (rinkdj-rcp) plays the music and serves every screen over
RCP; this package holds it with its web screen, as the user service
rinkdj-rcp (not enabled by default), the desktop client (Qt) and the
Stream Deck helper (rinkdj-deck) the desktop client starts.

%prep
%autosetup
# two README.md would land on the same path in the doc folder
cp clients/qt/README.md README-desktop.md
cp rcp/README.md README-rcp.md
cp clients/rcp-web/fonts/OFL.txt OFL-Barlow.txt

%build
# the Stream Deck helper the desktop app starts, and the RCP server
cargo build --release --locked -p rinkdj-deck
cargo build --release --locked -p rinkdj-rcp --features %{rcp_features}
%cmake -S clients/qt -G Ninja -DBUILD_TESTING=ON
%cmake_build

%check
cargo test --release --locked --workspace
cargo test --release --locked -p rinkdj-rcp --features %{rcp_features}
cd %{__cmake_builddir}
QT_QPA_PLATFORM=offscreen ctest -L unit --output-on-failure

%install
install -Dm755 target/release/rinkdj-deck %{buildroot}%{_bindir}/rinkdj-deck
install -Dm755 target/release/rinkdj-rcp %{buildroot}%{_bindir}/rinkdj-rcp
%cmake_install
# the RCP web screen, without its development tools (dev/: the fake server and the tests)
mkdir -p %{buildroot}%{_datadir}/rinkdj/rcp-web
cp -a clients/rcp-web/. %{buildroot}%{_datadir}/rinkdj/rcp-web/
rm -rf %{buildroot}%{_datadir}/rinkdj/rcp-web/dev
install -Dm644 rcp/default.example.toml %{buildroot}%{_datadir}/rinkdj/default.toml
# the game types (#49): the standard one and the examples, for every screen (the web screen has them in gametypes/ too)
mkdir -p %{buildroot}%{_datadir}/rinkdj/gametypes
install -m644 clients/rcp-web/gametypes/*.json %{buildroot}%{_datadir}/rinkdj/gametypes/
install -Dm755 packaging/rinkdj-rcp-start %{buildroot}%{_libexecdir}/rinkdj/rinkdj-rcp-start
sed -i 's|/usr/share/rinkdj/|%{_datadir}/rinkdj/|' %{buildroot}%{_libexecdir}/rinkdj/rinkdj-rcp-start
install -Dm644 packaging/rinkdj-rcp.service %{buildroot}%{_userunitdir}/rinkdj-rcp.service
sed -i 's|^ExecStart=.*|ExecStart=%{_libexecdir}/rinkdj/rinkdj-rcp-start|' %{buildroot}%{_userunitdir}/rinkdj-rcp.service
install -Dm644 packaging/rinkdj-desktop.desktop %{buildroot}%{_datadir}/applications/rinkdj-desktop.desktop
install -Dm644 assets/rinkdj.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/rinkdj.svg
install -Dm644 assets/rinkdj-256.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/rinkdj.png
install -Dm644 assets/rinkdj-64.png %{buildroot}%{_datadir}/icons/hicolor/64x64/apps/rinkdj.png
install -Dm644 packaging/60-rinkdj-streamdeck.rules %{buildroot}%{_udevrulesdir}/60-rinkdj-streamdeck.rules
desktop-file-validate %{buildroot}%{_datadir}/applications/rinkdj-desktop.desktop

%files
%license LICENSE clients/qt/fonts/OFL.txt OFL-Barlow.txt
%doc README.md README-desktop.md README-rcp.md
%{_bindir}/rinkdj-rcp
%{_libexecdir}/rinkdj/
%{_bindir}/rinkdj-desktop
%{_bindir}/rinkdj-deck
%{_datadir}/rinkdj/
%{_datadir}/applications/rinkdj-desktop.desktop
%{_datadir}/icons/hicolor/*/apps/rinkdj.*
%{_userunitdir}/rinkdj-rcp.service
%{_udevrulesdir}/60-rinkdj-streamdeck.rules

%changelog
* Mon Dec 21 2026 RinkDJ <noreply@users.noreply.github.com> - 0.1.0-1
- The old engine (rinkdj-engine), its service and the old web client are gone: rinkdj-rcp serves every screen

* Sun Dec 20 2026 RinkDJ <noreply@users.noreply.github.com> - 0.1.0-1
- The RCP server rinkdj-rcp, its web screen and the user service rinkdj-rcp (not enabled)
- Game types in /usr/share/rinkdj/gametypes: standard, a normal match, F10 poolspel

* Sat Dec 19 2026 RinkDJ <noreply@users.noreply.github.com> - 0.1.0-1
- First package: engine, desktop client, web client
