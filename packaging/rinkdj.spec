# RinkDJ: the engine, the desktop client and the web client in one package.
# Build: packaging/build-rpm.sh (in a container of the Fedora release to build for).
%global debug_package %{nil}

Name:           rinkdj
Version:        0.1.0
Release:        %{?nightly:0.%{nightly}}%{!?nightly:1}%{?dist}
Summary:        Music for hockey games: engine and desktop controller
# the program GPL-3.0-only; the Antonio font OFL-1.1; the slot photos CC0, CC-BY and CC-BY-SA or public domain
License:        GPL-3.0-only AND OFL-1.1-RFN AND CC0-1.0 AND CC-BY-2.0 AND CC-BY-SA-2.0 AND CC-BY-SA-3.0 AND LicenseRef-Fedora-Public-Domain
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
teams, break music, a queue and start points for every track. The engine
plays the music and serves every controller; this package holds the engine,
the desktop client (Qt) and the web client the engine serves to phones.

%prep
%autosetup
# two README.md would land on the same path in the doc folder
cp clients/qt/README.md README-desktop.md

%build
# the engine, and the Stream Deck helper the desktop app starts (rinkdj-rcp is not shipped yet)
cargo build --release --locked -p rinkdj-engine -p rinkdj-deck
%cmake -S clients/qt -G Ninja -DBUILD_TESTING=ON
%cmake_build

%check
cargo test --release --locked --workspace
cd %{__cmake_builddir}
QT_QPA_PLATFORM=offscreen ctest -L unit --output-on-failure

%install
install -Dm755 target/release/rinkdj-engine %{buildroot}%{_bindir}/rinkdj-engine
install -Dm755 target/release/rinkdj-deck %{buildroot}%{_bindir}/rinkdj-deck
%cmake_install
mkdir -p %{buildroot}%{_datadir}/rinkdj/web
cp -a clients/web/. %{buildroot}%{_datadir}/rinkdj/web/
install -Dm644 packaging/rinkdj-desktop.desktop %{buildroot}%{_datadir}/applications/rinkdj-desktop.desktop
install -Dm644 assets/rinkdj.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/rinkdj.svg
install -Dm644 assets/rinkdj-256.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/rinkdj.png
install -Dm644 assets/rinkdj-64.png %{buildroot}%{_datadir}/icons/hicolor/64x64/apps/rinkdj.png
install -Dm644 packaging/rinkdj-engine.service %{buildroot}%{_userunitdir}/rinkdj-engine.service
install -Dm644 packaging/60-rinkdj-streamdeck.rules %{buildroot}%{_udevrulesdir}/60-rinkdj-streamdeck.rules
sed -i 's|^ExecStart=.*|ExecStart=%{_bindir}/rinkdj-engine|' %{buildroot}%{_userunitdir}/rinkdj-engine.service
desktop-file-validate %{buildroot}%{_datadir}/applications/rinkdj-desktop.desktop

%files
%license LICENSE clients/qt/fonts/OFL.txt
%doc README.md README-desktop.md docs/protocol.md
%{_bindir}/rinkdj-engine
%{_bindir}/rinkdj-desktop
%{_bindir}/rinkdj-deck
%{_datadir}/rinkdj/
%{_datadir}/applications/rinkdj-desktop.desktop
%{_datadir}/icons/hicolor/*/apps/rinkdj.*
%{_userunitdir}/rinkdj-engine.service
%{_udevrulesdir}/60-rinkdj-streamdeck.rules

%changelog
* Sat Dec 19 2026 RinkDJ <noreply@users.noreply.github.com> - 0.1.0-1
- First package: engine, desktop client, web client
