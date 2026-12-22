import QtQuick
import Puckspin.Core

// A thin line with a round handle, − and + at its ends; `at` from 0 to 1.
Row {
    id: slide
    property string name
    property real at
    property real step: .06
    property int span: 130
    signal to(real at)
    component End: Txt {
        id: end
        signal clicked()
        width: 24; height: 38; horizontalAlignment: Text.AlignHCenter; px: 18; color: press.containsMouse ? Rink.strong : Rink.mute
        MouseArea { id: press; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: end.clicked() }
    }
    End { objectName: slide.name + "-less"; text: "−"; onClicked: slide.to(Math.max(0, slide.at - slide.step)) }
    Item {
        objectName: slide.name
        width: slide.span; height: 38
        Rectangle { y: 18; width: parent.width; height: 2; radius: 1; color: Rink.mix(Rink.mute, Rink.panel, .5) }
        Rectangle { x: slide.at * (parent.width - width); y: 13; width: 12; height: 12; radius: 6; color: pull.containsMouse || pull.pressed ? Rink.strong : Rink.mute }
        MouseArea {
            id: pull
            anchors.fill: parent; hoverEnabled: true; preventStealing: true; cursorShape: Qt.PointingHandCursor
            function go(x) { slide.to(Math.max(0, Math.min(1, (x - 6) / (width - 12)))) }
            onPressed: m => go(m.x)
            onPositionChanged: m => { if (pressed) go(m.x) }
        }
    }
    End { objectName: slide.name + "-more"; text: "+"; onClicked: slide.to(Math.min(1, slide.at + slide.step)) }
}
