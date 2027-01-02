#include "automation.h"
#include "deckdevice.h"
#include "deckrender.h"
#include "streamdeck.h"
#include "controller.h"
#include "shuttle.h"
#include "controls.h"
#include "deckkeys.h"
#include "util.h"

#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcplog.h"
#include "settings.h"

#include <cmath>
#include <QPointer>
#include <QCoreApplication>
#include <QElapsedTimer>
#include <algorithm>
#include <QGuiApplication>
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
#include <QTest>
#include <QWheelEvent>

Automation::Automation(QQuickWindow *window, Settings *settings, QObject *parent)
    : QObject(parent), m_window(window), m_settings(settings) {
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

/// How much of an item is seen: 1 whole, 0 nothing; a page that fades in is between.
static double seen(QQuickItem *item) {
    double o = 1;
    for (QQuickItem *p = item; p; p = p->parentItem())
        o *= p->isVisible() ? p->opacity() : 0;
    return o;
}

/// The main window, when it is shown, then the client's other windows (the OVCP terminal) that are open.
QList<QQuickWindow *> Automation::windows() const {
    QList<QQuickWindow *> out;
    if (!m_window)
        return out;
    if (m_window->isVisible()) // not while the splash is alone (#167)
        out << m_window;
    for (QWindow *w : QGuiApplication::topLevelWindows())
        if (auto *q = qobject_cast<QQuickWindow *>(w); q && q != m_window && q->isVisible())
            out << q;
    return out;
}

QQuickItem *Automation::find(const QString &name) const {
    QQuickItem *hidden = nullptr, *found = nullptr;
    for (QQuickWindow *w : windows())
        walk(w->contentItem(), [&](QQuickItem *it) {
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
    for (QQuickWindow *w : windows())
        walk(w->contentItem(), [&](QQuickItem *it) {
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

/// Scrolls the Flickables an item is in so that it shows in the window, as a user would before clicking it.
static void reveal(QQuickItem *it) {
    // Columns and Rows place their items when polished, before the next frame: right after something shows or hides
    // the positions are still the old ones, and a click there missed (#23). Lay them out now.
    for (QQuickItem *p = it; p; p = p->parentItem())
        p->ensurePolished();
    for (QQuickItem *p = it->parentItem(); p; p = p->parentItem()) {
        if (!p->inherits("QQuickFlickable"))
            continue;
        auto *content = p->property("contentItem").value<QQuickItem *>();
        if (!content)
            continue;
        const double y = it->mapToItem(content, QPointF(0, 0)).y();
        const double top = p->property("contentY").toDouble(), h = p->height();
        if (y >= top && y + it->height() <= top + h)
            continue;
        const double max = std::max(0.0, p->property("contentHeight").toDouble() - h);
        p->setProperty("contentY", std::clamp(y - 20, 0.0, max));
    }
}

static int keyCode(const QString &k, QString *text) {
    static const QHash<QString, int> keys{{"Space", Qt::Key_Space}, {"Escape", Qt::Key_Escape}, {"Return", Qt::Key_Return}, {"Delete", Qt::Key_Delete},
                                         {"Tab", Qt::Key_Tab}, {"Backspace", Qt::Key_Backspace},
                                         {"Up", Qt::Key_Up}, {"Down", Qt::Key_Down}, {"Left", Qt::Key_Left}, {"Right", Qt::Key_Right}};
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

    if (op == "twice") { // how soon after the first a press of a shortcut is a double tap, ms
        OvcpGame::twiceMs = req.value("ms").toInteger();
        return {{"ok", true}};
    }
    if (op == "names")
        return {{"ok", true}, {"names", QJsonArray::fromStringList(names(req.value("prefix").toString()))}};
    if (op == "state") {
        QJsonObject r{{"ok", true}, {"connected", ovcp && ovcp->connected()}, {"awake", awake && awake()}};
        r["opened"] = util ? util->lastOpened() : QString();
        if (ovcp)
            r["ovcp"] = QJsonObject{{"connected", ovcp->connected()}, {"address", ovcp->address()}, {"name", ovcp->name()},
                                   {"log", ovcpLog ? ovcpLog->text(200) : QString()}};
        return r;
    }
    if (op == "settings")
        return {{"ok", true}, {"skin", m_settings->skin()}, {"language", m_settings->language()}, {"covers", m_settings->covers()}, {"fullScreen", m_settings->fullScreen()}, {"tourSeen", m_settings->tourSeen()}, {"ovcp", m_settings->ovcpAddress()},
                {"beat", m_settings->beat()}, {"micOn", m_settings->micOn()}};
    if (op == "controllers") {
        if (!controls)
            return fail("no controllers");
        if (const QJsonObject p = req.value("plug").toObject(); !p.isEmpty()) {
            if (!FakeBus::fakes(p["kind"].toString()))
                return fail("not in memory");
            FakeBus::bus().plug({p["kind"].toString(), p["serial"].toString(), p["name"].toString(), p["model"].toString()});
        }
        if (const QJsonObject p = req.value("pull").toObject(); !p.isEmpty())
            FakeBus::bus().pull(p["kind"].toString(), p["serial"].toString());
        return {{"ok", true}, {"kept", m_settings->controllers()}, {"list", QJsonArray::fromVariantList(controls->list())}, {"found", QJsonArray::fromVariantList(controls->found())}};
    }
    const int nth = req.value("nth").toInt();
    if (op == "deck" || op == "controller" || op == "shuttle") {
        const QString kind = op == "controller" ? "midi" : op;
        if (!controls)
            return fail("no controllers");
        if (!controls->control(kind, nth)) // what it says of one that is off, as nothing was asked of it
            return req.size() > 1 + int(req.contains("nth")) ? fail("no " + op + " is added") : QJsonObject{{"ok", true}, {"enabled", false}, {"plugged", false}, {"deck", false}, {"keys", QJsonArray()}};
    }
    if (op == "deck") {
        auto *deck = qobject_cast<StreamDeck *>(controls->driverOf("deck", nth));
        const Control *set = controls->control("deck", nth);
        if (req.contains("model") || req.contains("unplug")) {
            // another model plugged in, or none (one in memory only)
            if (!FakeBus::fakes("deck"))
                return fail("not a fake Stream Deck");
            const Deck::Model &m = Deck::model(req.value("model").toString());
            req.contains("unplug") ? FakeBus::bus().pull("deck", set->serial()) : FakeBus::bus().plug({"deck", set->serial(), m.name, m.id});
        }
        if (req.contains("key")) {
            if (!deck->enabled())
                return fail("the Stream Deck is off");
            deck->key(req.value("key").toInt(), req.value("down").toBool());
        }
        if (req.contains("png")) {
            const QList<Deck::Face> keys = deck->faces();
            for (int k = 0; k < keys.size(); ++k)
                if (!Deck::image(keys[k], set->skin()).save(QString("%1/key-%2.png").arg(req.value("png").toString()).arg(k, 2, 10, QChar('0'))))
                    return fail("cannot write the key pictures");
        }
        return {{"ok", true}, {"enabled", deck->enabled()}, {"ovcp", deck->ovcpConnected()}, {"deck", deck->deckConnected()},
                {"error", deck->error()}, {"skin", set->skin()}, {"brightness", set->brightness()}, {"announce", set->announce()}, {"greet", set->greet()}, {"meter", set->meter()},
                {"model", deck->model()}, {"greeting", deck->greeting()}, {"greeted", deck->greeted()}, {"keys", deck->facesJson()}};
    }
    if (op == "controller") {
        auto *controller = qobject_cast<Controller *>(controls->driverOf("midi", nth));
        auto *fake = qobject_cast<FakeMidi *>(controller->midi());
        if ((req.contains("midi") || req.contains("plug")) && !fake)
            return fail("not a fake controller");
        if (req.contains("plug")) {
            const Control *set = controls->control("midi", nth);
            req.value("plug").toBool() ? FakeBus::bus().plug({"midi", set->serial(), set->device(), {}}) : FakeBus::bus().pull("midi", set->serial());
        }
        if (const QJsonArray m = req.value("midi").toArray(); m.size() == 3)
            fake->press(m[0].toInt(), m[1].toInt(), m[2].toInt());
        QJsonObject lights;
        if (fake)
            for (const QList<int> &m : fake->sent)
                lights[Controller::controlOf(m[0], m[1])] = m[2];
        return {{"ok", true}, {"enabled", controller->enabled()}, {"plugged", controller->plugged()}, {"learning", controller->learning()},
                {"rows", QJsonArray::fromVariantList(controller->rows())}, {"lights", lights}};
    }
    if (op == "shuttle") {
        auto *shuttle = qobject_cast<Shuttle *>(controls->driverOf("shuttle", nth));
        auto *fake = qobject_cast<FakeShuttle *>(shuttle->device());
        if ((req.contains("report") || req.contains("plug")) && !fake)
            return fail("not a fake shuttle");
        if (req.contains("plug")) {
            const Control *set = controls->control("shuttle", nth);
            req.value("plug").toBool() ? FakeBus::bus().plug({"shuttle", set->serial(), set->device(), {}}) : FakeBus::bus().pull("shuttle", set->serial());
        }
        if (req.contains("report"))
            fake->say(QByteArray::fromHex(req.value("report").toString().toLatin1()));
        return {{"ok", true}, {"enabled", shuttle->enabled()}, {"plugged", shuttle->plugged()}, {"learning", shuttle->learning()}, {"position", shuttle->position()}};
    }
    if (op == "shot") {
        QQuickWindow *w = m_window;
        if (req.contains("name")) {
            QQuickItem *it = find(name);
            if (!it || !it->window())
                return fail("no item called " + name);
            w = it->window();
        }
        const bool ok = w->grabWindow().save(req.value("path").toString());
        return ok ? QJsonObject{{"ok", true}} : fail("cannot save the screenshot");
    }
    if (op == "resize") {
        m_window->resize(req.value("w").toInt(m_window->width()), req.value("h").toInt(m_window->height()));
        return {{"ok", true}};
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
        Qt::KeyboardModifiers mods;
        for (const QJsonValue &m : req.value("modifiers").toArray()) {
            const QString k = m.toString().toLower();
            mods |= k == "ctrl" ? Qt::ControlModifier : k == "shift" ? Qt::ShiftModifier : k == "alt" ? Qt::AltModifier : Qt::NoModifier;
        }
        QQuickWindow *w = m_window;
        if (req.contains("name")) {
            QQuickItem *it = find(name);
            if (!it || !it->window())
                return fail("no item called " + name);
            w = it->window();
            // the item's window gets the key: make it the active one (another window, such as the OVCP terminal, may be)
            w->requestActivate();
            QCoreApplication::processEvents();
            it->forceActiveFocus();
        } else if (!w->isActive()) {
            // the main window, with the focus where the client has it
            w->requestActivate();
            QCoreApplication::processEvents();
        }
        if (mods) {
            // through the window system, as a real key: shortcuts see it (QTest is the public way in)
            QTest::keyPress(w, Qt::Key(key), mods);
            QTest::keyRelease(w, Qt::Key(key), mods);
            return {{"ok", true}};
        }
        QKeyEvent press(QEvent::KeyPress, key, Qt::NoModifier, text);
        QKeyEvent release(QEvent::KeyRelease, key, Qt::NoModifier, text);
        QCoreApplication::sendEvent(w, &press);
        // held down: as often again as the system would repeat it, and as fast, so that what a press does comes between (#885)
        for (int i = req.value("repeats").toInt(); i > 0; --i) {
            QTest::qWait(35);
            QKeyEvent again(QEvent::KeyPress, key, Qt::NoModifier, text, true);
            QCoreApplication::sendEvent(w, &again);
        }
        QCoreApplication::sendEvent(w, &release);
        return {{"ok", true}};
    }

    QQuickItem *it = find(name);
    if (op == "dialog") {
        // a file dialog is no item, and its window is the system's: seen, and saved through, from here (#431)
        QObject *dlg = nullptr;
        for (QQuickWindow *w : windows())
            walk(w->contentItem(), [&](QQuickItem *it) {
                for (QObject *o : it->children())
                    if (!dlg && o->objectName() == name)
                        dlg = o;
            });
        if (!dlg)
            return fail("no dialog called " + name);
        const bool open = dlg->property("visible").toBool();
        const QString file = dlg->property("selectedFile").toUrl().toLocalFile(), title = dlg->property("title").toString();
        if (req.contains("save")) {
            if (!open)
                return fail(name + " is not open");
            // while it is open its window decides the file: closed first, then as if that file had been accepted
            QMetaObject::invokeMethod(dlg, "close");
            dlg->setProperty("selectedFile", QUrl::fromLocalFile(req.value("save").toString()));
            QMetaObject::invokeMethod(dlg, "accepted");
        }
        return {{"ok", true}, {"open", open}, {"file", file}, {"title", title}};
    }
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
        // as the keys do: a field that is being edited is left alone by what the server tells meanwhile (#436)
        if (it->metaObject()->indexOfSignal("textEdited()") >= 0)
            QMetaObject::invokeMethod(it, "textEdited");
        return {{"ok", true}};
    }
    if (op == "press" || op == "release") {
        if (!shown(it))
            return fail(name + " is not visible");
        if (op == "press")
            reveal(it);
        QQuickWindow *w = it->window();
        const QPointF p = it->mapToScene(QPointF(it->width() / 2, it->height() / 2));
        const QPointF g = w->mapToGlobal(p);
        const QPointingDevice *dev = QPointingDevice::primaryPointingDevice();
        const bool down = op == "press";
        QMouseEvent e(down ? QEvent::MouseButtonPress : QEvent::MouseButtonRelease, p, p, g, Qt::LeftButton, down ? Qt::LeftButton : Qt::NoButton,
                      Qt::NoModifier, dev);
        QCoreApplication::sendEvent(w, &e);
        return {{"ok", true}};
    }
    if (op == "click") {
        reveal(it);
        QQuickWindow *w = it->window();
        // `at` of the way along it and `down` it, from 0 to 1: its middle when not given
        const QPointF p = it->mapToScene(QPointF(it->width() * req.value("at").toDouble(.5), it->height() * req.value("down").toDouble(.5)));
        const QPointF g = w ? w->mapToGlobal(p) : p;
        const QPointingDevice *dev = QPointingDevice::primaryPointingDevice();
        // the mouse gets there first, as a hand's does: some things show only then
        QMouseEvent move(QEvent::MouseMove, p, p, g, Qt::NoButton, Qt::NoButton, Qt::NoModifier, dev);
        if (w && it->isVisible())
            QCoreApplication::sendEvent(w, &move);
        if (!shown(it))
            return fail(name + " is not visible");
        if (!it->isEnabled())
            return fail(name + " is disabled");
        if (!w || !QRectF(QPointF(0, 0), w->size()).contains(p))
            return fail(name + " is outside the window");
        const Qt::MouseButton b = req.value("button").toString() == "right" ? Qt::RightButton : Qt::LeftButton;
        QMouseEvent press(QEvent::MouseButtonPress, p, p, g, b, b, Qt::NoModifier, dev);
        QMouseEvent release(QEvent::MouseButtonRelease, p, p, g, b, Qt::NoButton, Qt::NoModifier, dev);
        QCoreApplication::sendEvent(w, &press);
        QCoreApplication::sendEvent(w, &release);
        if (req.value("double").toBool()) {
            QMouseEvent twice(QEvent::MouseButtonDblClick, p, p, g, b, b, Qt::NoModifier, dev);
            QCoreApplication::sendEvent(w, &press);
            QCoreApplication::sendEvent(w, &twice);
            QCoreApplication::sendEvent(w, &release);
        }
        return {{"ok", true}};
    }
    if (op == "timed") {
        // #416: a click on `name`, and how long it is until the first frame that has `view`; the longest the screen then
        // stood still in the second after
        QQuickWindow *w = m_window;
        const QString view = req.value("view").toString();
        QElapsedTimer t;
        double frame = -1;
        const auto drawn = connect(w, &QQuickWindow::frameSwapped, this, [&] {
            if (frame < 0)
                if (QQuickItem *v = find(view); v && seen(v) > .5)
                    frame = t.nsecsElapsed() / 1e6;
        });
        t.start();
        const QJsonObject r = handle({{"op", "click"}, {"name", name}});
        const double click = t.nsecsElapsed() / 1e6;
        double last = click, still = 0;
        const double after = req.value("after").toDouble(1000);
        while (r.value("ok").toBool() && t.elapsed() < 10000 && (frame < 0 || t.nsecsElapsed() / 1e6 < frame + after)) {
            QCoreApplication::processEvents(QEventLoop::AllEvents, 5);
            const double now = t.nsecsElapsed() / 1e6;
            still = std::max(still, now - last);
            last = now;
        }
        disconnect(drawn);
        if (!r.value("ok").toBool())
            return r;
        if (frame < 0)
            return fail(view + " was not drawn in 10 s");
        return {{"ok", true}, {"click", click}, {"frame", frame}, {"still", still}};
    }
    if (op == "place") {
        // where it is in its window, and whether it or something in it has the keys (#422)
        const QRectF r = it->mapRectToScene(QRectF(0, 0, it->width(), it->height()));
        const QQuickItem *has = it->window() ? it->window()->activeFocusItem() : nullptr;
        return {{"ok", true}, {"x", r.x()}, {"y", r.y()}, {"w", r.width()}, {"h", r.height()}, {"keys", has && (has == it || it->isAncestorOf(has))}};
    }
    if (op == "finger") {
        // a finger on the item, held there for `ms`, and let go of (#422)
        static QPointingDevice *const screen = QTest::createTouchDevice();
        reveal(it);
        if (!shown(it))
            return fail(name + " is not visible");
        QQuickWindow *w = it->window();
        const QPoint p = it->mapToScene(QPointF(it->width() * req.value("at").toDouble(.5), it->height() * req.value("down").toDouble(.5))).toPoint();
        QTest::touchEvent(w, screen).press(1, p);
        for (QElapsedTimer t = [] { QElapsedTimer t; t.start(); return t; }(); t.elapsed() < req.value("ms").toInt();)
            QCoreApplication::processEvents(QEventLoop::AllEvents, 5);
        QTest::touchEvent(w, screen).release(1, p);
        return {{"ok", true}};
    }
    if (op == "wheel") {
        // `by` notches of the wheel up over the item, or as much by two fingers on a touchpad: Qt Quick tells them apart (#344)
        static const QPointingDevice pad("touchpad", 7, QInputDevice::DeviceType::TouchPad, QPointingDevice::PointerType::Finger,
                                         QInputDevice::Capability::Position | QInputDevice::Capability::Scroll | QInputDevice::Capability::PixelScroll, 2, 0);
        QQuickWindow *w = it->window();
        const QPointF p = it->mapToScene(QPointF(it->width() * req.value("at").toDouble(.5), it->height() / 2)), g = w->mapToGlobal(p);
        const bool fingers = req.value("fingers").toBool();
        const Qt::KeyboardModifiers mods = req.value("modifier") == "ctrl" ? Qt::ControlModifier : req.value("modifier") == "shift" ? Qt::ShiftModifier : Qt::NoModifier;
        const QPoint all(0, qRound(120 * req.value("by").toDouble(1)));
        for (int i = 0; i < 10; ++i) {
            QWheelEvent e(p, g, fingers ? all / 100 : QPoint(), all / 10, Qt::NoButton, mods, Qt::NoScrollPhase, false, Qt::MouseEventNotSynthesized,
                          fingers ? &pad : QPointingDevice::primaryPointingDevice());
            QCoreApplication::sendEvent(w, &e);
        }
        return {{"ok", true}};
    }
    if (op == "pinch") {
        // two fingers on a touchpad, `by` times as far apart as they began, at `at` of the item's width
        QQuickWindow *w = it->window();
        const QPointF p = it->mapToScene(QPointF(it->width() * req.value("at").toDouble(.5), it->height() / 2)), g = w->mapToGlobal(p);
        const double step = std::pow(req.value("by").toDouble(2), 1 / 8.0) - 1;
        auto send = [&](Qt::NativeGestureType t, double value) {
            QNativeGestureEvent e(t, QPointingDevice::primaryPointingDevice(), 2, p, p, g, value, QPointF());
            QCoreApplication::sendEvent(w, &e);
        };
        send(Qt::BeginNativeGesture, 0);
        for (int i = 0; i < 8; ++i)
            send(Qt::ZoomNativeGesture, step);
        send(Qt::EndNativeGesture, 0);
        return {{"ok", true}};
    }
    if (op == "drag") {
        // press on the item, move in steps to the middle of the item `to`, let go: a drag as a hand makes it (#82)
        QQuickItem *to = find(req.value("to").toString());
        if (!to)
            return fail("no item called " + req.value("to").toString());
        reveal(to);
        reveal(it);
        if (!shown(it) || !shown(to))
            return fail("not visible");
        QQuickWindow *w = it->window();
        // `begin`: how far along the item it is taken, its middle when not given
        const auto taken = [&] { return it->mapToScene(QPointF(it->width() * req.value("begin").toDouble(.5), it->height() / 2)); };
        // `at`: how far along `to` it is taken, 0 its left edge and 1 its right one
        const auto aim = [&] { return to->mapToScene(QPointF(to->width() * req.value("at").toDouble(.5), to->height() * req.value("down").toDouble(.5))); };
        const QPointingDevice *dev = QPointingDevice::primaryPointingDevice();
        auto send = [&](QEvent::Type t, QPointF p, Qt::MouseButtons held) {
            // a move is of no button: with one, Qt Quick takes it for another press and gives it to the item there
            QMouseEvent e(t, p, p, w->mapToGlobal(p), t == QEvent::MouseMove ? Qt::NoButton : Qt::LeftButton, held, Qt::NoModifier, dev);
            QCoreApplication::sendEvent(w, &e);
            QCoreApplication::processEvents();
        };
        const QPointer<QQuickItem> item = it, over = to;
        send(QEvent::MouseMove, taken(), Qt::NoButton);
        // what came with the move is laid out before the press: a song just added lies on the first one until then, and was taken instead
        if (!item || !over)
            return fail("gone");
        reveal(to);
        reveal(it);
        if (!shown(it) || !shown(to))
            return fail("not visible");
        const QPointF from = taken(), dest = aim();
        send(QEvent::MouseButtonPress, from, Qt::LeftButton);
        for (QElapsedTimer t = [] { QElapsedTimer t; t.start(); return t; }(); t.elapsed() < req.value("wait").toInt();) // held still first (#1027)
            QCoreApplication::processEvents(QEventLoop::AllEvents, 5);
        const int steps = 12;
        for (int i = 1; i <= steps; ++i)
            send(QEvent::MouseMove, from + (dest - from) * i / steps, Qt::LeftButton);
        if (!req.value("hold").toBool()) // held: to look at the screen in the middle of a drag
            send(QEvent::MouseButtonRelease, dest, Qt::NoButton);
        return {{"ok", true}};
    }
    if (op == "carry") {
        // what a held drag holds goes on to the middle of the item, or `at`, and is still held
        const QPointF p = it->mapToScene(QPointF(it->width() * req.value("at").toDouble(.5), it->height() / 2));
        QMouseEvent e(QEvent::MouseMove, p, p, it->window()->mapToGlobal(p), Qt::NoButton, Qt::LeftButton, Qt::NoModifier, QPointingDevice::primaryPointingDevice());
        QCoreApplication::sendEvent(it->window(), &e);
        return {{"ok", true}};
    }
    if (op == "drop") {
        // lets go of what a held drag holds, over the middle of the item, or `at`
        const QPointF p = it->mapToScene(QPointF(it->width() * req.value("at").toDouble(.5), it->height() / 2));
        QMouseEvent e(QEvent::MouseButtonRelease, p, p, it->window()->mapToGlobal(p), Qt::LeftButton, Qt::NoButton, Qt::NoModifier, QPointingDevice::primaryPointingDevice());
        QCoreApplication::sendEvent(it->window(), &e);
        return {{"ok", true}};
    }
    return fail("unknown op " + op);
}
