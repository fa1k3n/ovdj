#pragma once
// The automation port for the Robot tests (DC-15): off unless the client is started with --automation PORT,
// and then it listens on 127.0.0.1 only. One JSON request per line, one JSON answer per line.
//
//   {"op":"find","name":N}             exists, visible, enabled, text
//   {"op":"click","name":N,"button":"left|right"}
//   {"op":"press","name":N} / {"op":"release","name":N}   a mouse button held down on N and let go (a 3 s hold)
//   {"op":"text","name":N}             the item's text, or its first descendant's that has one
//   {"op":"prop","name":N,"prop":P}
//   {"op":"type","name":N,"text":T}    sets a text field's text
//   {"op":"key","key":"F1|Space|Escape|Return|Tab|Up|Down|<letter>","modifiers":["ctrl","shift","alt"],"name":N}
//                                      to the window with item N (the main window without it); with modifiers it goes
//                                      through the window system, as a real key does, so shortcuts see it
//   {"op":"dialog","name":N,"save":F}  a file dialog: whether it is open, its title and file; with save it saves as F
//   {"op":"names","prefix":P}          the visible items whose objectName starts with P
//   {"op":"state"}                     whether the client is connected to the OVCP server; its OVCP connection
//                                      and the latest 200 messages the OVCP terminal shows; whether the display is kept on
//   {"op":"settings"}                  skin, covers, ovcp
//   {"op":"controllers"}               those added in Setup, as they are kept and as the page has them; with "plug":{kind, serial,
//                                      name, model} one in memory is plugged in, with "pull":{kind, serial} it is pulled out
//   The next three are about the first controller of their kind, or with "nth":N the one after N others.
//   {"op":"deck"}                      a Stream Deck: enabled, ovcp, deck (plugged in), error, its settings and
//                                      keys (the 32 faces shown); with "key":K and "down":true|false it presses or
//                                      lets go of key K as the deck would; with "png":DIR it writes each key's
//                                      picture to DIR/key-NN.png
//   {"op":"shuttle"}                   the ShuttlePRO: enabled, plugged, learning, position; with "report":"0001000000" (hex) or
//                                     "plug":false the fake one says it
//   {"op":"controller"}                the DJ controller: enabled, plugged, rows and lights (control → 0–127); with
//                                      "midi":[status,a,b] a message comes from it, with "plug":true|false it is put in or
//                                      pulled out (the fake one only)
//   {"op":"shot","path":F,"name":N}    saves a screenshot (of the window with item N)
// Items are found in every window of the client: the main window first, then the others (the OVCP terminal).
//   {"op":"resize","w":W,"h":H}         the main window's size
//   {"op":"quit"}

#include <QJsonObject>
#include <QObject>
#include <QPointer>
#include <QTcpServer>

#include <functional>

class QQuickItem;
class QQuickWindow;
class Settings;
class OvcpClient;
class OvcpLogView;
class Controls;

class Automation : public QObject {
    Q_OBJECT
public:
    Automation(QQuickWindow *window, Settings *settings, QObject *parent = nullptr);
    bool listen(quint16 port);
    quint16 port() const { return m_server.serverPort(); }
    /// When set, the state op tells the last web page the client would have opened.
    class Util *util = nullptr;
    OvcpClient *ovcp = nullptr;
    OvcpLogView *ovcpLog = nullptr;
    Controls *controls = nullptr;
    /// Whether the display is kept on (#767).
    std::function<bool()> awake;

    QJsonObject handle(const QJsonObject &request);

    /// The item with this objectName, visible ones first; nullptr when there is none.
    QQuickItem *find(const QString &name) const;

private:
    QList<QQuickWindow *> windows() const;
    QStringList names(const QString &prefix) const;
    static QString textOf(QQuickItem *item);

    QTcpServer m_server;
    QPointer<QQuickWindow> m_window;
    Settings *m_settings;
};
