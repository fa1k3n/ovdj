import QtQuick
import QtQuick.Dialogs
import Ovdj.Core

// The system's own window to choose or save a file. OV DJ Desktop's window goes on taking presses while it is open, so that Stop now
// works (#707); the page behind it can change meanwhile, so what is asked for is remembered when it opens. Open it with choose().
// Qt's own default closes the main window for presses. On Windows, NonModal would give Qt's own file window in place of the system's,
// so there the window that is closed is a hidden one of its own.
FileDialog {
    readonly property bool windows: Qt.platform.os === "windows"
    modality: windows ? Qt.WindowModal : Qt.NonModal
    function choose() {
        if (visible) return
        if (windows) parentWindow = Util.fileOwner()
        open()
    }
}
