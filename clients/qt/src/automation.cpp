#include "automation.h"
#include "util.h"

#include "engineclient.h"
#include "settings.h"

#include <QCoreApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QPointingDevice>
#include <QQuickItem>
#include <QQuickWindow>
#include <QTcpSocket>
#include <QTimer>
#include <functional>

Automation::Automation(QQuickWindow *window, EngineClient *client, Settings *settings, QObject *parent)
    : QObject(parent), m_window(window), m_client(client), m_settings(settings) {
    connect(&m_server, &QTcpServer::newConnection, this, [this] {
        while (QTcpSocket *s = m_server.nextPendingConnection()) {
            connect(s, &QTcpSocket::disconnected, s, &QObject::deleteLater);
            connect(s, &QTcpSocket::readyRead, this, [this, s] {
                while (s->canReadLine()) {
                    const QJsonObject req = QJsonDocument::fromJson(s->readLine()).object();
                    s->write(QJsonDocument(handle(req)).toJson(QJsonDocument::Compact) + "\n");
                }
            });
        }
    });
}

bool Automation::listen(quint16 port) { return m_server.listen(QHostAddress::LocalHost, port); }

static void walk(QQuickItem *item, const std::function<void(QQuickItem *)> &f) {
    if (!item)
        return;
    f(item);
    for (QQuickItem *c : item->childItems())
        walk(c, f);
}

static bool shown(QQuickItem *item) {
    if (!item->isVisible() || item->opacity() == 0)
        return false;
    for (QQuickItem *p = item->parentItem(); p; p = p->parentItem())
        if (p->opacity() == 0)
            return false;
    return true;
}

QQuickItem *Automation::find(const QString &name) const {
    if (!m_window)
        return nullptr;
    QQuickItem *hidden = nullptr, *found = nullptr;
    walk(m_window->contentItem(), [&](QQuickItem *it) {
        if (found || it->objectName() != name)
            return;
        if (shown(it))
            found = it;
        else if (!hidden)
            hidden = it;
    });
    return found ? found : hidden;
}

QStringList Automation::names(const QString &prefix) const {
    QStringList out;
    if (m_window)
        walk(m_window->contentItem(), [&](QQuickItem *it) {
            if (it->objectName().startsWith(prefix) && shown(it) && !out.contains(it->objectName()))
                out << it->objectName();
        });
    return out;
}

QString Automation::textOf(QQuickItem *item) {
    QString text;
    bool done = false;
    walk(item, [&](QQuickItem *it) {
        if (done)
            return;
        const QVariant v = it->property("text");
        if (v.isValid() && (it == item || !v.toString().isEmpty())) {
            text = v.toString();
            done = true;
        }
    });
    return text;
}

static int keyCode(const QString &k, QString *text) {
    static const QHash<QString, int> keys{{"Space", Qt::Key_Space}, {"Escape", Qt::Key_Escape}, {"Return", Qt::Key_Return},
                                         {"Tab", Qt::Key_Tab}, {"Backspace", Qt::Key_Backspace}};
    if (keys.contains(k)) {
        *text = k == "Space" ? " " : k == "Return" ? "\r" : k == "Tab" ? "\t" : k == "Escape" ? "\x1b" : "";
        return keys.value(k);
    }
    if (k.size() >= 2 && k.startsWith('F')) {
        bool ok = false;
        const int n = k.mid(1).toInt(&ok);
        if (ok && n >= 1 && n <= 12)
            return Qt::Key_F1 + n - 1;
    }
    if (k.size() == 1) {
        *text = k;
        return QKeySequence(k.toUpper())[0].key();
    }
    return 0;
}

QJsonObject Automation::handle(const QJsonObject &req) {
    const QString op = req.value("op").toString(), name = req.value("name").toString();
    auto fail = [](const QString &e) { return QJsonObject{{"ok", false}, {"error", e}}; };
    if (!m_window)
        return fail("no window");

    if (op == "names")
        return {{"ok", true}, {"names", QJsonArray::fromStringList(names(req.value("prefix").toString()))}};
    if (op == "state") {
        QJsonObject r{{"ok", true}, {"connected", m_client->connected()}, {"state", m_client->stateJson()}};
        r["sessions"] = QJsonArray::fromVariantList(m_client->sessions());
        r["opened"] = util ? util->lastOpened() : QString();
        return r;
    }
    if (op == "settings")
        return {{"ok", true}, {"skin", m_settings->skin()}, {"covers", m_settings->covers()}, {"engine", m_settings->engineUrl()}};
    if (op == "shot") {
        const bool ok = m_window->grabWindow().save(req.value("path").toString());
        return ok ? QJsonObject{{"ok", true}} : fail("cannot save the screenshot");
    }
    if (op == "quit") {
        QTimer::singleShot(0, qApp, &QCoreApplication::quit);
        return {{"ok", true}};
    }
    if (op == "key") {
        QString text;
        const int key = keyCode(req.value("key").toString(), &text);
        if (!key)
            return fail("unknown key " + req.value("key").toString());
        QKeyEvent press(QEvent::KeyPress, key, Qt::NoModifier, text);
        QKeyEvent release(QEvent::KeyRelease, key, Qt::NoModifier, text);
        QCoreApplication::sendEvent(m_window, &press);
        QCoreApplication::sendEvent(m_window, &release);
        return {{"ok", true}};
    }

    QQuickItem *it = find(name);
    if (op == "find") {
        if (!it)
            return {{"ok", true}, {"exists", false}, {"visible", false}};
        return {{"ok", true}, {"exists", true}, {"visible", shown(it)}, {"enabled", it->isEnabled()}, {"text", textOf(it)}};
    }
    if (!it)
        return fail("no item called " + name);
    if (op == "text")
        return {{"ok", true}, {"text", textOf(it)}};
    if (op == "prop") {
        const QVariant v = it->property(req.value("prop").toString().toUtf8());
        if (!v.isValid())
            return fail(name + " has no property " + req.value("prop").toString());
        return {{"ok", true}, {"value", QJsonValue::fromVariant(v.typeId() == QMetaType::QColor ? QVariant(v.toString()) : v)}};
    }
    if (op == "type") {
        it->forceActiveFocus();
        if (!it->setProperty("text", req.value("text").toString()))
            return fail(name + " takes no text");
        return {{"ok", true}};
    }
    if (op == "click") {
        if (!shown(it))
            return fail(name + " is not visible");
        if (!it->isEnabled())
            return fail(name + " is disabled");
        const QPointF p = it->mapToScene(QPointF(it->width() / 2, it->height() / 2));
        if (!QRectF(QPointF(0, 0), m_window->size()).contains(p))
            return fail(name + " is outside the window");
        const Qt::MouseButton b = req.value("button").toString() == "right" ? Qt::RightButton : Qt::LeftButton;
        const QPointF g = m_window->mapToGlobal(p);
        const QPointingDevice *dev = QPointingDevice::primaryPointingDevice();
        QMouseEvent move(QEvent::MouseMove, p, p, g, Qt::NoButton, Qt::NoButton, Qt::NoModifier, dev);
        QMouseEvent press(QEvent::MouseButtonPress, p, p, g, b, b, Qt::NoModifier, dev);
        QMouseEvent release(QEvent::MouseButtonRelease, p, p, g, b, Qt::NoButton, Qt::NoModifier, dev);
        QCoreApplication::sendEvent(m_window, &move);
        QCoreApplication::sendEvent(m_window, &press);
        QCoreApplication::sendEvent(m_window, &release);
        return {{"ok", true}};
    }
    return fail("unknown op " + op);
}
