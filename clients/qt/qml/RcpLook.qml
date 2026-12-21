pragma Singleton
import QtQuick
import RinkDJ.Core

// The look of the RCP In-game screen, as the approved #14 mockups (design/ux/14-*.png) and the web screen's style.css:
// dark, or Solarized light with the skin Solarized Light (DC-31). Pad text sizes from RcpGame.padText (DC-32).
QtObject {
    readonly property bool light: AppSettings.skin === "solarized-light"
    readonly property color bg: light ? "#fdf6e3" : "#0d1f26"
    readonly property color panel: light ? Qt.rgba(253 / 255, 246 / 255, 227 / 255, .9) : Qt.rgba(17 / 255, 39 / 255, 47 / 255, .82)
    readonly property color panel2: light ? "#eee8d5" : "#173a40"
    readonly property color line: light ? "#e2dbc4" : "#2a4a53"
    readonly property color text: light ? "#073642" : "#eef3f4"
    readonly property color mute: light ? "#657b83" : "#9ab0b5"
    readonly property color acc: light ? "#2aa198" : "#5fe0d4"
    readonly property color acc2: light ? "#2aa198" : "#3dd6c4"
    readonly property color home: light ? "#cb4b16" : "#f0a050"
    readonly property color pink: light ? "#d33682" : "#e58bb7"
    readonly property color violet: light ? "#6c71c4" : "#a99cf0"
    readonly property color yellow: light ? "#b58900" : "#f0c94a"
    readonly property color ok: light ? "#859900" : "#4ad07a"
    readonly property color danger: light ? "#dc322f" : "#e0605a"
    readonly property color coral: light ? "#cb4b16" : "#f08a6a"
    readonly property color navon: light ? "#e3eee9" : "#17414a"
    readonly property color navtext: light ? "#586e75" : "#c4d3d6"
    readonly property color bar: light ? Qt.rgba(253 / 255, 246 / 255, 227 / 255, .75) : Qt.rgba(8 / 255, 20 / 255, 25 / 255, .6)
    readonly property color navbg: light ? Qt.rgba(253 / 255, 246 / 255, 227 / 255, .6) : Qt.rgba(8 / 255, 20 / 255, 25 / 255, .5)
    readonly property color menu: light ? "#fdf6e3" : "#0f252c"
    readonly property color wave: light ? "#c9c3ad" : "#5e7b82"
    readonly property color annTop: light ? Qt.rgba(238 / 255, 249 / 255, 246 / 255, .92) : "#14454a"
    readonly property color annBottom: light ? Qt.rgba(238 / 255, 249 / 255, 246 / 255, .92) : "#103a40"
    readonly property color annsub: light ? "#586e75" : "#d6e8ea"
    // Announce while the music is down: a strong red on every skin, not to be missed
    readonly property color alert: "#d32020"
    readonly property color onalert: "#ffffff"
    readonly property color onacc: light ? "#fdf6e3" : "#0c2a2c"
    readonly property color stopnow: light ? "#dc322f" : "#f3a29c"
    readonly property color stopnow2: light ? "#a4524c" : "#c99894"
    readonly property color emptyName: light ? "#657b83" : "#b7c6c9"
    readonly property color playingTrack: light ? "#073642" : "#e8d6c4"
    readonly property color presetPlaying: light ? "#cb4b16" : "#f3c08a"
    readonly property color sw: light ? "#d6cfb8" : "#3a5158"
    // the Game sheet: khaki paper, the same in both skins
    readonly property color paper: "#d6c9a0"
    readonly property color paper2: "#cbbd91"
    readonly property color ink: "#2a2216"
    readonly property color inkmute: "#7a6d4c"
    readonly property color rule: "#b8a87c"
    readonly property color brown: "#2e2717"
    readonly property color brownt: "#e8dcb3"
    readonly property color brownline: "#6d6243"

    readonly property string font: "Barlow"
    readonly property string mono: Qt.fontFamilies().indexOf("Source Code Pro") >= 0 ? "Source Code Pro"
        : Qt.fontFamilies().indexOf("Noto Sans Mono") >= 0 ? "Noto Sans Mono" : "DejaVu Sans Mono"

    // pad text (Setup): Small, Medium (the default), Large
    readonly property string padText: RcpGame.padText
    readonly property int padName: padText === "small" ? 20 : padText === "large" ? 27 : 23
    readonly property int padTrack: padText === "small" ? 14 : padText === "large" ? 17 : 15
    readonly property int ppadName: padText === "small" ? 14 : padText === "large" ? 17 : 15
    readonly property real ppadLen: padText === "small" ? 11.5 : padText === "large" ? 13 : 12

    // a colour's name (picked by the lane's name), or a lane's own colour "#rrggbb" (#49)
    function tok(name) {
        if (/^#[0-9a-fA-F]{6}$/.test(name || "")) return name
        return ({ acc: acc, home: home, violet: violet, pink: pink, yellow: yellow, coral: coral, ok: ok })[name] || violet
    }
}
