#include "ovcpadmin.h"

#include "ovcpclient.h"
#include "ovcpline.h"

#include <QDate>
#include <QJsonArray>
#include <QJsonDocument>
#include <QLocale>
#include <QRegularExpression>
#include <QSaveFile>
#include <QUrl>

static QString times(int n) { return n == 1 ? OvcpAdmin::tr("1 time") : OvcpAdmin::tr("%1 times").arg(n); }

OvcpAdmin::OvcpAdmin(OvcpClient *client, QObject *parent) : QObject(parent), m_client(client) {
    connect(client, &OvcpClient::accessChanged, this, [this] {
        if (m_was == on())
            return;
        m_was = on();
        clear(); // another server's, or no longer for this screen
        emit changed(); // nothing is asked before the tab is opened
    });
    connect(client, &OvcpClient::stateChanged, this, &OvcpAdmin::changed);
    connect(client, &OvcpClient::event, this, [this](const QString &name) {
        if (name == "ADMIN" && on() && !m_screens.isEmpty())
            screensAgain();
    });
}

bool OvcpAdmin::on() const { return m_client->admin(); }

bool OvcpAdmin::closed() const { return m_client->state().value("session").toObject().value("private").toBool(); }

void OvcpAdmin::clear() {
    m_games.clear();
    m_screens.clear();
    m_sponsors.clear();
    m_sponsorsOf.clear();
    m_saved.clear();
    m_checked.clear();
    m_busy = 0;
}

void OvcpAdmin::ask(const QString &line, std::function<void(const OvcpMessage &)> done) {
    if (!m_client->connected()) {
        emit refused(tr("Not connected to the server"));
        return;
    }
    ++m_busy;
    m_client->request(line, [this, done](const OvcpMessage &m) {
        m_busy = qMax(0, m_busy - 1);
        done(m);
        emit changed();
    });
    emit changed();
}

void OvcpAdmin::refresh() {
    if (!on())
        return;
    ask("PLAYLOG GAMES", [this](const OvcpMessage &m) {
        if (!m.ok())
            return;
        m_games.clear();
        for (const QJsonValue &v : QJsonDocument::fromJson(m.body.value(0).toUtf8()).array()) {
            const QJsonObject g = v.toObject();
            const QString day = g.value("time").toString().left(10), home = g.value("home").toString(), away = g.value("away").toString();
            const QString teams = home.isEmpty() && away.isEmpty() ? QString() : home + " – " + away;
            m_games << QVariantMap{{"game", g.value("game").toInt()},
                                   {"day", day},
                                   {"shown", QLocale().toString(QDate::fromString(day, Qt::ISODate), "d MMM yyyy")},
                                   {"teams", teams.isEmpty() ? g.value("session").toString() : teams},
                                   {"songs", g.value("plays").toInt()}};
        }
    });
    screensAgain();
    askSponsors();
}

static QString period(int game, const QString &from, const QString &to) {
    QString s;
    if (game > 0)
        s += QString(" GAME %1").arg(game);
    if (!from.isEmpty())
        s += " FROM " + from;
    if (!to.isEmpty())
        s += " TO " + to;
    return s;
}

void OvcpAdmin::sponsorsIn(int game, const QString &from, const QString &to) {
    m_sponsorsOf = "PLAYLOG SPONSORS" + period(game, from, to);
    askSponsors();
}

void OvcpAdmin::askSponsors() {
    if (!on() || m_sponsorsOf.isEmpty())
        return;
    ask(m_sponsorsOf, [this, of = m_sponsorsOf](const OvcpMessage &m) {
        if (of != m_sponsorsOf)
            return; // another game was chosen meanwhile
        m_sponsors.clear();
        for (const QJsonValue &v : QJsonDocument::fromJson(m.ok() ? m.body.value(0).toUtf8() : QByteArray()).array()) {
            const QString name = v.toObject().value("sponsor").toString();
            const int n = v.toObject().value("plays").toInt();
            m_sponsors << QVariantMap{{"name", name}, {"times", n}, {"text", name + " · " + times(n)}};
        }
    });
}

void OvcpAdmin::screensAgain() {
    ask("PAIRED", [this](const OvcpMessage &m) {
        if (!m.ok())
            return;
        m_screens.clear();
        for (const QString &l : m.body) {
            const QJsonObject s = QJsonDocument::fromJson(l.toUtf8()).object();
            if (s.isEmpty() || s.value("readonly").toBool())
                continue; // one that may only look cannot be an admin
            const QString name = s.value("name").toString();
            m_screens << QVariantMap{{"name", name}, {"admin", s.value("admin").toBool()}, {"me", name == m_client->pairedName()}};
        }
    });
}

QString OvcpAdmin::sponsorFile(const QString &sponsor, const QString &day, const QString &form) {
    static const QRegularExpression no(R"([\\/:*?"<>|])");
    const QString name = QString(sponsor).replace(no, "-");
    return tr("Sponsor report") + (name.isEmpty() ? QString() : " " + name) + (day.isEmpty() ? QString() : " " + day) + (form == "TEXT" ? ".txt" : ".csv");
}

QString OvcpAdmin::fileName(const QString &day, const QString &form) {
    return tr("Songs played") + (day.isEmpty() ? QString() : " " + day) + (form == "TEXT" ? ".txt" : ".csv");
}

bool OvcpAdmin::isDay(const QString &day) {
    static const QRegularExpression iso("^\\d{4}-\\d{2}-\\d{2}$");
    return iso.match(day).hasMatch() && QDate::fromString(day, Qt::ISODate).isValid();
}

static QString songs(int n) { return n == 1 ? OvcpAdmin::tr("1 song") : OvcpAdmin::tr("%1 songs").arg(n); }

bool OvcpAdmin::write(const OvcpMessage &m, const QString &file, const QString &none, const std::function<QString(int)> &n) {
    const QUrl url(file);
    const QString path = url.isLocalFile() ? url.toLocalFile() : file;
    const auto bad = [this](const QString &why) {
        m_saved = {{"text", why}, {"more", QString()}, {"bad", true}};
        return false;
    };
    if (!m.ok())
        return bad(m.code == 404 ? tr("That game is not in the list any more.") : tr("The server could not read the list."));
    const QJsonObject r = m.json();
    const int plays = r.value("plays").toInt();
    if (!plays)
        return bad(none);
    QSaveFile f(path);
    const QByteArray text = r.value("text").toString().toUtf8();
    if (!f.open(QIODevice::WriteOnly) || f.write(text) != text.size() || !f.commit())
        return bad(tr("Could not save it: %1").arg(f.errorString()));
    m_saved = {{"text", tr("Saved %1: %2").arg(n(plays), path)}, {"more", QString()}, {"bad", false}};
    return true;
}

static QString unknownLength(const QJsonObject &r) {
    const int e = r.value("no_end").toInt();
    return !e ? QString() : OvcpAdmin::tr("It is not known how long %1 heard: still playing, or the power went.").arg(e == 1 ? OvcpAdmin::tr("1 of them was") : OvcpAdmin::tr("%1 of them were").arg(e));
}

void OvcpAdmin::saveSponsor(const QString &sponsor, int game, const QString &from, const QString &to, const QString &form, const QString &file) {
    m_saved.clear();
    const QString in = QLocale().language() == QLocale::Swedish ? "SV" : "EN", of = sponsor.isEmpty() ? QString("*") : OvcpLine::quote(sponsor);
    ask("PLAYLOG EXPORT" + period(game, from, to) + " AS " + form + " SPONSOR " + of + " IN " + in, [this, file](const OvcpMessage &m) {
        if (!write(m, file, tr("Nothing was played for a sponsor then. Nothing is saved."), times))
            return;
        QStringList more{unknownLength(m.json())};
        if (!m.json().value("ok").toBool())
            more << tr("The list was changed afterwards, and the report says so. Check it below.");
        more.removeAll(QString());
        m_saved["more"] = more.join('\n');
    });
}

void OvcpAdmin::save(int game, const QString &from, const QString &to, const QString &form, const QString &file) {
    m_saved.clear();
    ask("PLAYLOG EXPORT" + period(game, from, to) + " AS " + form, [this, file](const OvcpMessage &m) {
        if (!write(m, file, tr("No songs were played then. Nothing is saved."), songs))
            return;
        const QJsonObject r = m.json();
        QStringList more;
        if (const int c = r.value("no_composer").toInt())
            more << tr("%1 no composer, and STIM asks for it: add it to the files, or by hand in the report.").arg(c == 1 ? tr("1 of them has") : tr("%1 of them have").arg(c));
        if (const QString e = unknownLength(r); !e.isEmpty())
            more << e;
        if (!r.value("ok").toBool())
            more << tr("The list was changed afterwards, and the report says so. Check it below.");
        m_saved["more"] = more.join('\n');
    });
}

void OvcpAdmin::check(const QString &sum) {
    // the reports before #442 have it at the end of a sentence, in one cell: that can be pasted whole
    static const QRegularExpression hex("(?<![0-9a-z])[0-9a-f]{64}(?![0-9a-z])");
    const QString given = sum.trimmed().toLower(), s = hex.match(given).captured();
    if (!given.isEmpty() && s.isEmpty()) {
        m_checked = {{"text", tr("That is not a check sum: it is the 64 letters and digits at the end of a report.")}, {"more", QString()}, {"bad", true}};
        emit changed();
        return;
    }
    m_checked.clear();
    ask("PLAYLOG VERIFY" + (s.isEmpty() ? QString() : " " + s), [this, s](const OvcpMessage &m) {
        if (!m.ok()) {
            m_checked = {{"text", tr("The server could not read the list.")}, {"more", QString()}, {"bad", true}};
            return;
        }
        const QJsonObject r = m.json();
        const QJsonArray faults = r.value("faults").toArray();
        const bool ok = r.value("ok").toBool(), lost = !s.isEmpty() && r.value("found").isNull();
        QStringList what;
        for (qsizetype i = 0; i < qMin<qsizetype>(faults.size(), 5); ++i)
            what << faults[i].toObject().value("what").toString();
        if (faults.size() > 5)
            what << tr("and %1 more").arg(faults.size() - 5);
        QStringList more;
        if (!what.isEmpty())
            more << what.join("; ") + ".";
        if (!s.isEmpty())
            more << (lost ? tr("The report with that check sum does not hold: what it was made from is not in the list.") : tr("The report with that check sum still holds."));
        m_checked = {{"text", ok ? tr("Nothing was changed in the list's %1 entries.").arg(r.value("entries").toInt()) : tr("The list was changed afterwards.")},
                     {"more", more.join('\n')},
                     {"bad", !ok || lost}};
    });
}

void OvcpAdmin::setClosed(bool on) {
    ask(QString("SESSION PRIVATE ") + (on ? "ON" : "OFF"), [this](const OvcpMessage &m) {
        if (!m.ok())
            emit refused(m.code == 403 ? tr("Stop the music first") : tr("The server did not do it"));
    });
}

void OvcpAdmin::setAdmin(const QString &name, bool on) {
    ask("ADMIN " + OvcpLine::quote(name) + (on ? " ON" : " OFF"), [this](const OvcpMessage &m) {
        if (!m.ok())
            emit refused(tr("The server did not do it"));
        else if (this->on())
            screensAgain();
    });
}
