import QtQuick

// Text as text, never markup (DC-13), in the skin's font.
Text {
    property bool u: false
    property bool num: false
    property real px: 15
    color: Rink.ink
    font.family: num ? Rink.mono : Rink.font
    font.features: num ? { "tnum": 1 } : {} // digits of one width, so that times do not jump
    font.pixelSize: px
    font.capitalization: u ? Rink.caps : Font.MixedCase
    font.letterSpacing: u ? Rink.tracking * px : 0
    textFormat: Text.PlainText
    elide: Text.ElideRight
    verticalAlignment: Text.AlignVCenter
}
