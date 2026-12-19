import QtQuick
import RinkDJ.Core

// Made-up cover art; hidden when cover art is switched off (DC-11).
Image {
    property string title
    property bool played: false
    property int size: 42
    width: size
    height: size
    visible: AppSettings.covers && title !== ""
    sourceSize: Qt.size(size * 2, size * 2)
    source: title !== "" ? Util.coverUrl(title, played) : ""
    smooth: true
}
