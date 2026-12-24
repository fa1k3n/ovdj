#include "ovcpvenues.h"
#include "ovcpclient.h"
#include "ovcpline.h"
#include "ovcprules.h"

#include <QDate>
#include <QDir>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSaveFile>
#include <QStorageInfo>
#include <QUrl>
#ifdef Q_OS_UNIX
#include <unistd.h>
#endif
#ifdef Q_OS_WIN
#include <windows.h>
#endif

OvcpVenues::OvcpVenues(OvcpClient *client, QObject *parent)
    : QObject(parent), m_client(client), m_store(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop") {
    m_venue = m_store.value("venue/name").toString();
    m_look.setInterval(2000);
    connect(&m_look, &QTimer::timeout, this, &OvcpVenues::look);
    connect(client, &OvcpClient::stateChanged, this, &OvcpVenues::takeLists);
    takeLists();
}

void OvcpVenues::setLooking(bool on) {
    m_lookers = qMax(0, m_lookers + (on ? 1 : -1));
    on = m_lookers > 0;
    if (on == looking())
        return;
    if (on) {
        look();
        m_look.start();
    } else {
        m_look.stop();
    }
    emit lookingChanged();
}

#ifdef Q_OS_WIN
/// A USB stick, not a disk of the computer's own.
static bool isStick(const QString &root) { return GetDriveTypeW(reinterpret_cast<const wchar_t *>(QDir::toNativeSeparators(root).utf16())) == DRIVE_REMOVABLE; }
/// As Explorer shows it: its name, or without one the letter.
static QString stickName(const QStorageInfo &s) { return s.name().isEmpty() ? s.rootPath().left(2) : s.name(); }
#else
static bool isStick(const QString &root) { return root.startsWith("/run/media/") || root.startsWith("/media/") || root.startsWith("/Volumes/"); }
static QString stickName(const QStorageInfo &s) { return QDir(s.rootPath()).dirName(); }
#endif

/// Where the desktop puts what is plugged in: /run/media/USER/NAME, /media/USER/NAME, on a Mac /Volumes/NAME, on Windows
/// a drive letter.
/// OVDJ_STICKS (tests): a folder whose folders are the sticks.
void OvcpVenues::look() {
    QVariantList now;
    const QString fake = qEnvironmentVariable("OVDJ_STICKS");
    if (!fake.isEmpty()) {
        for (const QFileInfo &d : QDir(fake).entryInfoList(QDir::Dirs | QDir::NoDotAndDotDot, QDir::Name))
            now << QVariantMap{{"name", d.fileName()}, {"path", d.filePath()}};
    } else {
        for (const QStorageInfo &s : QStorageInfo::mountedVolumes()) {
            const QString root = s.rootPath();
            if (s.isReady() && !s.isReadOnly() && isStick(root))
                now << QVariantMap{{"name", stickName(s)}, {"path", root}};
        }
    }
    // the venues' lists on them: by what the file says it is, in its first line or two
    QVariantList files, plans;
    for (const QVariant &s : now) {
        const QVariantMap stick = s.toMap();
        for (const QFileInfo &i : QDir(stick.value("path").toString()).entryInfoList({"*.json"}, QDir::Files, QDir::Time)) {
            QFile f(i.filePath());
            if (!f.open(QIODevice::ReadOnly))
                continue;
            if (f.peek(120).contains("\"ovdj-songs\"")) {
                files << QVariantMap{{"name", i.completeBaseName()}, {"path", i.filePath()}, {"stick", stick.value("name")}};
            } else if (f.size() <= (1 << 20)) {
                const QJsonObject o = QJsonDocument::fromJson(f.readAll()).object();
                if (o.value("format").toString() == "rinkdj-game-type")
                    plans << QVariantMap{{"name", o.value("name").toString()}, {"path", i.filePath()}, {"stick", stick.value("name")},
                                         {"venue", o.value("venue").toString()}, {"songs", int(o.value("songs").toArray().size())}};
            }
        }
    }
    if (now == m_sticks && files == m_files && plans == m_plans)
        return;
    m_sticks = now;
    m_files = files;
    m_plans = plans;
    emit sticksChanged();
}

QString OvcpVenues::age(qint64 made, const QDateTime &now) {
    const qint64 days = QDateTime::fromSecsSinceEpoch(made).date().daysTo(now.date());
    return days <= 0 ? tr("made today") : days == 1 ? tr("made yesterday") : tr("made %1 days ago").arg(days);
}

void OvcpVenues::takeLists() {
    const QDateTime now = QDateTime::currentDateTime();
    QVariantList lists;
    QVariantMap planned;
    for (const QJsonValue &v : m_client->state().value("venues").toArray()) {
        const QJsonObject o = v.toObject();
        const qint64 made = o.value("made").toInteger();
        const QVariantMap one{{"venue", o.value("venue").toString()}, {"songs", o.value("songs").toInt()}, {"using", o.value("using").toBool()},
                              {"age", age(made, now)}, {"old", made < now.addDays(-30).toSecsSinceEpoch()}};
        lists << one;
        if (o.value("using").toBool())
            planned = one;
    }
    if (lists == m_lists)
        return;
    m_lists = lists;
    m_planned = planned;
    emit listsChanged();
}

void OvcpVenues::ask(const QString &cmd, const QString &failed) {
    const QString id = m_client->request(cmd, [this, failed](const OvcpMessage &m) {
        if (!m.ok())
            emit toast(m.code == 400 ? tr("The server is too old for this") : failed);
    });
    if (id.isEmpty())
        emit toast(tr("Not connected to the server"));
}

void OvcpVenues::read(const QString &from) {
    const QUrl url(from);
    QFile f(url.isLocalFile() ? url.toLocalFile() : from);
    if (!f.open(QIODevice::ReadOnly)) {
        emit toast(tr("Cannot read %1").arg(f.fileName()));
        return;
    }
    const QJsonObject list = f.size() > (64 << 20) ? QJsonObject() : QJsonDocument::fromJson(f.readAll()).object();
    if (list.value("format").toString() != "ovdj-songs") {
        emit toast(tr("%1 is not a venue's list of songs").arg(QFileInfo(f).fileName()));
        return;
    }
    ask("VENUE IMPORT " + QString::fromUtf8(QJsonDocument(list).toJson(QJsonDocument::Compact)), tr("The server cannot use this list"));
}

void OvcpVenues::use(const QString &venue) { ask("VENUE USE " + (venue.isEmpty() ? QString("NONE") : OvcpLine::quote(venue)), tr("That venue's list is gone")); }

void OvcpVenues::remove(const QString &venue) { ask("VENUE REMOVE " + OvcpLine::quote(venue), tr("That venue's list is gone")); }

void OvcpVenues::checked(const QString &clip) { ask(QString("POINTS %1 CHECKED").arg(OvcpLine::quote(clip)), tr("That song is gone")); }

void OvcpVenues::find(const QString &clip) {
    const auto say = [this, clip](const QString &state, const QString &text, const QVariantList &tracks = {}) {
        m_search = {{"clip", clip}, {"state", state}, {"text", text}, {"tracks", tracks}};
        emit searchChanged();
    };
    say("asking", tr("Asking Spotify …"));
    const QString id = m_client->request("STREAMING FIND " + OvcpLine::quote(clip), [this, clip, say](const OvcpMessage &m) {
        if (m_search.value("clip").toString() != clip)
            return; // another song is asked about since
        if (!m.ok())
            return say("failed", m.code == 503 ? tr("Spotify is off or not logged in on the server (Setup › Spotify)") : tr("Spotify could not be asked"));
        QVariantList tracks;
        for (const QJsonValue &v : QJsonDocument::fromJson(m.body.value(0).toUtf8()).array()) {
            const QJsonObject o = v.toObject();
            tracks << QVariantMap{{"clip", o.value("clip").toString()},   {"title", o.value("title").toString()},
                                  {"artist", o.value("artist").toString()}, {"length", o.value("length").toDouble() / 1000},
                                  {"by", o.value("by").toString()},       {"longer", o.value("longer").toDouble() / 1000}};
        }
        say("found", tracks.isEmpty() ? tr("Spotify has nothing like it. You can plan with it all the same.") : QString(), tracks);
    });
    if (id.isEmpty())
        say("failed", tr("Not connected to the server"));
}

void OvcpVenues::match(const QString &clip, const QString &track) {
    ask(QString("STREAMING MATCH %1 %2").arg(OvcpLine::quote(clip), track.isEmpty() ? QString("NONE") : OvcpLine::quote(track)), tr("Not a track of Spotify's"));
    m_search.clear();
    emit searchChanged();
}

QString OvcpVenues::fileName(const QString &venue) {
    return OvcpRules::gameTypeFile(venue + " songs " + QDate::currentDate().toString(Qt::ISODate));
}

void OvcpVenues::save(const QString &venue, const QString &to) {
    const QString name = venue.simplified();
    if (name.isEmpty()) {
        emit toast(tr("Type the venue's name first"));
        return;
    }
    if (name != m_venue) {
        m_venue = name;
        m_store.setValue("venue/name", name);
        emit venueChanged();
    }
    const QUrl url(to);
    QString path = url.isLocalFile() ? url.toLocalFile() : to;
    if (QFileInfo(path).isDir())
        path = QDir(path).filePath(fileName(name));
    const QString id = m_client->request("MEDIA EXPORT " + OvcpLine::quote(name), [this, path](const OvcpMessage &m) {
        const QJsonObject list = m.json();
        if (!m.ok() || list.value("format").toString() != "ovdj-songs") {
            emit toast(m.code == 503 ? tr("Not saved: the server is still reading its music folder. Try again in a moment.")
                       : m.code == 400 || m.code == 403 ? tr("Not saved: the server is too old for this")
                                       : tr("Not saved: %1").arg(OvcpRules::refusalReason(m.head)));
            return;
        }
        QSaveFile f(path);
        bool ok = f.open(QIODevice::WriteOnly) && f.write(QJsonDocument(list).toJson(QJsonDocument::Indented)) >= 0 && f.flush();
#ifdef Q_OS_UNIX
        ok = ok && ::fsync(f.handle()) == 0; // on the stick, not only on its way there
#endif
        if (!ok || !f.commit()) {
            emit toast(tr("Cannot write %1").arg(path));
            return;
        }
        emit saved(path, int(list.value("songs").toArray().size()));
    });
    if (id.isEmpty())
        emit toast(tr("Not saved: not connected to the server"));
}
