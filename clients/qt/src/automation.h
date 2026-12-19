#pragma once
// The automation port for the Robot tests (DC-15): off unless the client is started with --automation PORT,
// and then it listens on 127.0.0.1 only. One JSON request per line, one JSON answer per line.
//
//   {"op":"find","name":N}             exists, visible, enabled, text
//   {"op":"click","name":N,"button":"left|right"}
//   {"op":"text","name":N}             the item's text, or its first descendant's that has one
//   {"op":"prop","name":N,"prop":P}
//   {"op":"type","name":N,"text":T}    sets a text field's text
//   {"op":"key","key":"F1|Space|Escape|Return|Tab|<letter>"}
//   {"op":"names","prefix":P}          the visible items whose objectName starts with P
//   {"op":"state"}                     the game state the client holds, and whether it is connected
//   {"op":"settings"}                  skin, covers, engine
//   {"op":"shot","path":F}             saves a screenshot
//   {"op":"quit"}

#include <QJsonObject>
#include <QObject>
#include <QPointer>
#include <QTcpServer>

class QQuickItem;
class QQuickWindow;
class EngineClient;
class Settings;

class Automation : public QObject {
    Q_OBJECT
public:
    Automation(QQuickWindow *window, EngineClient *client, Settings *settings, QObject *parent = nullptr);
    bool listen(quint16 port);
    quint16 port() const { return m_server.serverPort(); }
    /// When set, the state op tells the last web page the client would have opened.
    class Util *util = nullptr;

    QJsonObject handle(const QJsonObject &request);

    /// The item with this objectName, visible ones first; nullptr when there is none.
    QQuickItem *find(const QString &name) const;

private:
    QStringList names(const QString &prefix) const;
    static QString textOf(QQuickItem *item);

    QTcpServer m_server;
    QPointer<QQuickWindow> m_window;
    EngineClient *m_client;
    Settings *m_settings;
};
