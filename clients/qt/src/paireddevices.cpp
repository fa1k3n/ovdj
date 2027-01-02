#include "paireddevices.h"

#include "names.h"
#include "ovcpclient.h"
#include "ovcpline.h"
#include "ovcprules.h"

#include <QDateTime>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>

#include <algorithm>

PairedDevices::PairedDevices(OvcpClient *client, QObject *parent) : QObject(parent), m_client(client) {
    m_again.setSingleShot(true);
    connect(&m_again, &QTimer::timeout, this, &PairedDevices::ask);
    connect(client, &OvcpClient::accessChanged, this, [this] {
        clear();
        askPassword();
        ask();
    });
    connect(client, &OvcpClient::connectedChanged, this, [this] {
        if (!m_client->connected())
            clear();
    });
    connect(client, &OvcpClient::event, this, [this](const QString &name, const QJsonObject &body) {
        if (name == "PASSWORD") {
            m_password = body.value("set").toBool();
            emit changed();
            askUsers();
        } else if (name == "PAIRED" || name == "UNPAIRED" || name == "KEEP" || name == "ROLE" || name == "ADMIN" || name == "USER") {
            ask();
        }
    });
}

void PairedDevices::setOpen(bool on) {
    if (m_open == on)
        return;
    m_open = on;
    if (on) {
        ask();
    } else {
        m_again.stop();
    }
    emit changed();
}

void PairedDevices::clear() {
    m_list.clear();
    m_users.clear();
    m_first.clear();
    m_lends = m_password = m_busy = false;
    m_wrong.clear();
    emit changed();
}

QString PairedDevices::leftOf(qint64 seconds) {
    const qint64 min = (seconds + 59) / 60;
    return min >= 60 ? tr("%1 h %2 min left").arg(min / 60).arg(min % 60) : tr("%1 min left").arg(min);
}

void PairedDevices::ask() {
    if (!m_open || !m_client->may("admin"))
        return;
    m_client->request("PAIRED", [this](const OvcpMessage &m) {
        if (!m.ok())
            return;
        QVariantList all, first;
        qint64 next = 60; // seconds until something here says another thing
        for (const QString &l : m.body) {
            const QJsonObject d = QJsonDocument::fromJson(l.toUtf8()).object();
            if (d.isEmpty())
                continue;
            const QString name = d.value("name").toString(), way = d.value("way").toString(), by = d.value("by").toString();
            const QString user = d.value("user").toString();
            const bool me = name == m_client->pairedName(), on = d.value("connected").toBool(), lends = d.contains("left"), kept = !d.value("left").isDouble();
            const qint64 left = d.value("left").toInteger(), away = d.value("away").toInteger(-1);
            if (lends && !kept && left > 0)
                next = std::min(next, left + 1);
            const QString role = d.contains("role") ? d.value("role").toString() : d.value("admin").toBool() ? "admin" : d.value("readonly").toBool() ? "viewer" : "dj";
            QString how = !user.isEmpty()   ? tr("Password, as %1").arg(user)
                          : way == "password" ? tr("Engine password")
                          : way == "code"   ? by.isEmpty() ? tr("QR code") : tr("QR code, from %1").arg(by)
                          : way == "pin"    ? tr("PIN")
                                            : QString();
            if (lends && !kept && left <= 0)
                how = tr("Its 6 hours are over");
            // these are not let in for a time
            const bool stays = !lends || way == "password" || (kept && (role == "admin" || role == "dj"));
            all << QVariantMap{{"name", name},
                               {"me", me},
                               {"user", user},
                               {"connected", on},
                               {"where", me ? tr("This computer") : on && !user.isEmpty() ? tr("In use by %1").arg(user) : on ? tr("Connected") : away >= 0 ? tr("Last here %1 min ago").arg((away + 59) / 60) : tr("Not connected")},
                               {"role", role},
                               {"roleName", OvcpRules::roleName(role)},
                               {"left", stays ? tr("Stays") : kept ? tr("Kept") : left > 0 ? leftOf(left) : tr("Until it disconnects")},
                               {"how", how},
                               {"lends", lends && !stays},
                               {"kept", kept}};
            if (way == "password" && user.isEmpty())
                first << all.last();
        }
        std::ranges::stable_sort(all, [](const QVariant &a, const QVariant &b) {
            const QVariantMap x = a.toMap(), y = b.toMap();
            return x["me"].toBool() != y["me"].toBool() ? x["me"].toBool() : x["name"].toString().localeAwareCompare(y["name"].toString()) < 0;
        });
        if (m_open)
            m_again.start(int(next * 1000));
        m_first = first;
        if (std::exchange(m_list, all) != all)
            emit changed();
        askUsers();
    });
}

void PairedDevices::askPassword() {
    if (!m_client->may("admin"))
        return;
    m_client->request("PASSWORD", [this](const OvcpMessage &m) {
        m_lends = m.ok(); // 501: no box, and 400: an older engine
        m_password = m.ok() && m.json().value("set").toBool();
        emit changed();
        askUsers();
    });
}

void PairedDevices::order(const QString &line) {
    m_client->request(line, [this](const OvcpMessage &m) { m.ok() ? ask() : refused(m); });
}

void PairedDevices::refused(const OvcpMessage &m) {
    const QString why = OvcpRules::refusalReason(m.head);
    emit toast(why.isEmpty() ? tr("%1 did not do it: %2").arg(Names::engine(), m.head) : why.at(0).toUpper() + why.mid(1));
}

void PairedDevices::keep(const QString &name, bool on) { order("KEEP " + OvcpLine::quote(name) + (on ? " ON" : " OFF")); }

void PairedDevices::setRole(const QString &name, const QString &role) { order("ROLE " + OvcpLine::quote(name) + " " + role.toUpper()); }

QVariantList PairedDevices::roles() const {
    QVariantList all;
    if (m_client->hasRoles())
        for (const QString r : {"admin", "dj", "volunteer", "viewer"})
            all << QVariantMap{{"is", r}, {"name", OvcpRules::roleName(r)}, {"says", OvcpRules::roleSays(r, false)}};
    return all;
}

void PairedDevices::forget(const QString &name) {
    if (name == m_client->pairedName())
        m_client->unpair([this](const OvcpMessage &m) { refused(m); });
    else
        order("UNPAIR " + OvcpLine::quote(name));
}

void PairedDevices::clearWrong() {
    if (m_wrong.isEmpty())
        return;
    m_wrong.clear();
    emit changed();
}

void PairedDevices::choose(const QString &password, const QString &line, const std::function<void()> &then) {
    if (m_busy)
        return;
    const auto no = [this](const QString &why) {
        m_busy = false;
        m_wrong = why;
        emit changed();
    };
    if (password.size() < 8)
        return no(tr("A password has at least 8 characters."));
    m_wrong.clear();
    m_busy = !m_client
                  ->request(line,
                            [this, no, then](const OvcpMessage &m) {
                                if (!m.ok()) {
                                    const QString why = OvcpRules::refusalReason(m.head);
                                    return no(m.code == 503   ? tr("Too many wrong passwords. Try again later.")
                                              : why.isEmpty() ? tr("The password was not changed. Try again in a moment.")
                                                              : why.at(0).toUpper() + why.mid(1) + ".");
                                }
                                m_busy = false;
                                if (then)
                                    then();
                                emit changed();
                                emit passwordKept();
                            })
                  .isEmpty();
    if (!m_busy)
        return no(tr("%1 does not answer").arg(Names::engine()));
    emit changed();
}

void PairedDevices::setPassword(const QString &password) {
    choose(password, "PASSWORD " + OvcpLine::quote(password), [this] { m_password = true; });
}

void PairedDevices::addUser(const QString &name, const QString &role, const QString &password) {
    const QString who = name.trimmed();
    if (who.isEmpty()) {
        m_wrong = tr("The user needs a name.");
        emit changed();
        return;
    }
    choose(password, "USER ADD " + OvcpLine::quote(who) + " " + role.toUpper() + " " + OvcpLine::quote(password));
}

void PairedDevices::setUserPassword(const QString &name, const QString &password, const QString &old) {
    choose(password, "USER PASSWORD " + OvcpLine::quote(name) + " " + OvcpLine::quote(password) + (old.isEmpty() ? QString() : " " + OvcpLine::quote(old)));
}

void PairedDevices::setUserRole(const QString &name, const QString &role) { order("USER ROLE " + OvcpLine::quote(name) + " " + role.toUpper()); }

void PairedDevices::logOut(const QString &name) { order("USER LOGOUT " + OvcpLine::quote(name)); }

void PairedDevices::removeUser(const QString &name) { order("USER REMOVE " + OvcpLine::quote(name)); }

void PairedDevices::askUsers() {
    if (!m_open || !m_lends || !m_client->may("admin"))
        return;
    m_client->request("USER LIST", [this](const OvcpMessage &m) {
        QVariantList all;
        const auto add = [&](const QString &name, bool first, bool me, bool here, const QString &away, const QString &role, const QStringList &on) {
            all << QVariantMap{{"name", name},
                               {"first", first},
                               {"me", me},
                               {"here", here},
                               {"where", me ? tr("You") : here ? tr("Here now") : away},
                               {"role", role},
                               {"roleName", OvcpRules::roleName(role)},
                               {"count", on.isEmpty() ? tr("No computer") : on.size() == 1 ? tr("1 computer") : tr("%1 computers").arg(on.size())},
                               {"devices", on.join(", ")}};
        };
        // whoever has the engine's password is the first
        if (m_password) {
            QStringList on;
            bool me = false, here = false;
            for (const QVariant &v : std::as_const(m_first)) {
                const QVariantMap d = v.toMap();
                on << d["name"].toString();
                me |= d["me"].toBool();
                here |= d["connected"].toBool();
            }
            add(OvcpRules::roleName("admin"), true, me, here, tr("Not connected"), "admin", on);
        }
        for (const QString &l : m.ok() ? m.body : QStringList()) { // 400: an engine from before the users
            const QJsonObject u = QJsonDocument::fromJson(l.toUtf8()).object();
            if (u.isEmpty())
                continue;
            const qint64 seen = u.value("last_seen").toInteger();
            const QString away = seen ? tr("Last here %1").arg(QLocale().toString(QDateTime::fromSecsSinceEpoch(seen).date(), QLocale::ShortFormat)) : tr("Has not logged in yet");
            add(u.value("name").toString(), false, u.value("name").toString() == m_client->user(), u.value("connected").toBool(), away, u.value("role").toString(),
                u.value("devices").toVariant().toStringList());
        }
        if (std::exchange(m_users, all) != all)
            emit changed();
    });
}

void PairedDevices::removePassword() { order("PASSWORD NONE"); }
