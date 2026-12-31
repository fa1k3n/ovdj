#include "keepawake.h"

#include "names.h"
#include "ovcpclient.h"

#include <QJsonObject>

#include <optional>

#ifdef Q_OS_WIN
#include <windows.h>
#else
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusServiceWatcher>
#endif

namespace {

/// Asks nobody, and says what it is told to.
class NoLock : public AwakeLock {
public:
    explicit NoLock(bool held) : m_held(held) {}
    void take() override {
        QMetaObject::invokeMethod(this, [this] { emit answered(m_held); }, Qt::QueuedConnection);
    }
    void letGo() override {}

private:
    bool m_held;
};

#ifdef Q_OS_WIN
class SystemLock : public AwakeLock {
public:
    void take() override {
        // it is this thread's, the one of the window, which lives as long as the app
        const bool held = SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) != 0;
        QMetaObject::invokeMethod(this, [this, held] { emit answered(held); }, Qt::QueuedConnection);
    }
    void letGo() override { SetThreadExecutionState(ES_CONTINUOUS); }
};
#else
/// `org.freedesktop.ScreenSaver`, which GNOME and KDE have: it keeps the display on, and the computer from going to sleep by itself.
/// Where nobody answers to it, the desktop portal. Both let go when the app's connection to the bus ends.
/// What was held is lost with the service that held it, and is asked for again.
class SystemLock : public AwakeLock {
public:
    SystemLock() {
        m_watch.setConnection(QDBusConnection::sessionBus());
        m_watch.setWatchedServices({Saver, Portal});
        m_watch.setWatchMode(QDBusServiceWatcher::WatchForOwnerChange);
        connect(&m_watch, &QDBusServiceWatcher::serviceOwnerChanged, this, [this](const QString &name, const QString &was) {
            if (!was.isEmpty()) {
                if (name == QLatin1String(Saver))
                    m_cookie.reset();
                else
                    m_request.clear();
            }
            m_again = m_asking;
            if (m_wanted)
                take();
        });
    }
    void take() override {
        m_wanted = true;
        if (m_asking || m_cookie || !m_request.isEmpty())
            return;
        m_asking = true;
        m_again = false;
        QDBusMessage m = QDBusMessage::createMethodCall(Saver, "/org/freedesktop/ScreenSaver", Saver, "Inhibit");
        m << Names::desktop() << QStringLiteral("Music or a game");
        call(m, [this](const QDBusMessage &r) {
            if (r.type() == QDBusMessage::ReplyMessage && !r.arguments().isEmpty()) {
                m_cookie = r.arguments().first().toUInt();
                return done(true);
            }
            QDBusMessage p = QDBusMessage::createMethodCall(Portal, "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Inhibit", "Inhibit");
            // 4: no sleep, 8: the session does not count as idle
            p << QString() << uint(4 | 8) << QVariantMap{{"reason", "Music or a game"}};
            call(p, [this](const QDBusMessage &r) {
                if (r.type() == QDBusMessage::ReplyMessage && !r.arguments().isEmpty())
                    m_request = r.arguments().first().value<QDBusObjectPath>().path();
                done(!m_request.isEmpty());
            });
        });
    }
    void letGo() override {
        m_wanted = false;
        if (m_cookie) {
            QDBusMessage m = QDBusMessage::createMethodCall(Saver, "/org/freedesktop/ScreenSaver", Saver, "UnInhibit");
            m << *m_cookie;
            QDBusConnection::sessionBus().send(m);
            m_cookie.reset();
        }
        if (!m_request.isEmpty()) {
            QDBusConnection::sessionBus().send(QDBusMessage::createMethodCall(Portal, m_request, "org.freedesktop.portal.Request", "Close"));
            m_request.clear();
        }
    }

private:
    static constexpr const char *Saver = "org.freedesktop.ScreenSaver", *Portal = "org.freedesktop.portal.Desktop";

    void call(const QDBusMessage &m, std::function<void(const QDBusMessage &)> then) {
        auto *w = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(m, 5000), this);
        connect(w, &QDBusPendingCallWatcher::finished, this, [w, then = std::move(then)] {
            w->deleteLater();
            then(w->reply());
        });
    }
    void done(bool held) {
        m_asking = false;
        if (!m_wanted)
            letGo(); // not wanted any more when the answer came
        emit answered(held);
        if (!held && m_wanted && m_again)
            take(); // a service came while it was asked
    }

    QDBusServiceWatcher m_watch;
    std::optional<uint> m_cookie;
    QString m_request;
    bool m_wanted = false, m_asking = false, m_again = false;
};
#endif

} // namespace

std::unique_ptr<AwakeLock> AwakeLock::ofTheSystem() {
    const QString test = qEnvironmentVariable("OVDJ_AWAKE");
    if (test == "fake" || test == "refused")
        return std::make_unique<NoLock>(test == "fake");
    return std::make_unique<SystemLock>();
}

KeepAwake::KeepAwake(OvcpClient *client, std::unique_ptr<AwakeLock> lock, QObject *parent, int look, int after)
    : QObject(parent), m_client(client), m_lock(std::move(lock)), m_after(after) {
    m_look.setInterval(look);
    connect(&m_look, &QTimer::timeout, this, &KeepAwake::look);
    connect(m_lock.get(), &AwakeLock::answered, this, [this](bool held) {
        if (held == !m_refused)
            return;
        m_refused = !held;
        emit changed();
    });
}

void KeepAwake::begin() {
    m_look.start();
    look();
    if (!m_holds) { // only to know whether it may
        m_lock->take();
        m_lock->letGo();
    }
}

void KeepAwake::look() {
    if (needed())
        m_last.start();
    const bool on = m_last.isValid() && m_last.elapsed() < m_after;
    if (on != m_holds)
        ask(on);
}

void KeepAwake::ask(bool on) {
    m_holds = on;
    if (on)
        m_lock->take();
    else
        m_lock->letGo();
}

/// A song that sounds, or a game whose clock moves: one left standing yesterday, or a song on pause, keeps nothing awake.
bool KeepAwake::needed() {
    if (m_sounds && m_sounds())
        return true;
    if (!m_client->connected()) {
        m_seen = false; // what the clock did meanwhile is not known
        return false;
    }
    const QJsonObject state = m_client->state(), match = state.value("match").toObject();
    const QString clock = match.value("clock").toString();
    const bool moved = m_seen && clock != m_clock;
    m_seen = !state.isEmpty();
    m_clock = clock;
    return moved || match.value("running").toBool();
}
