#include "rcpvenues.h"
#include "rcpclient.h"
#include "rcpline.h"
#include "rcprules.h"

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

RcpVenues::RcpVenues(RcpClient *client, QObject *parent)
    : QObject(parent), m_client(client), m_store(QSettings::IniFormat, QSettings::UserScope, "puckspin", "desktop") {
    m_venue = m_store.value("venue/name").toString();
    m_look.setInterval(2000);
    connect(&m_look, &QTimer::timeout, this, &RcpVenues::look);
}

void RcpVenues::setLooking(bool on) {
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

/// Where the desktop puts what is plugged in: /run/media/USER/NAME, /media/USER/NAME, on a Mac /Volumes/NAME.
/// PUCKSPIN_STICKS (tests): a folder whose folders are the sticks.
void RcpVenues::look() {
    QVariantList now;
    const QString fake = qEnvironmentVariable("PUCKSPIN_STICKS");
    if (!fake.isEmpty()) {
        for (const QFileInfo &d : QDir(fake).entryInfoList(QDir::Dirs | QDir::NoDotAndDotDot, QDir::Name))
            now << QVariantMap{{"name", d.fileName()}, {"path", d.filePath()}};
    } else {
        for (const QStorageInfo &s : QStorageInfo::mountedVolumes()) {
            const QString root = s.rootPath();
            if (s.isReady() && !s.isReadOnly() && (root.startsWith("/run/media/") || root.startsWith("/media/") || root.startsWith("/Volumes/")))
                now << QVariantMap{{"name", QDir(root).dirName()}, {"path", root}};
        }
    }
    if (now == m_sticks)
        return;
    m_sticks = now;
    emit sticksChanged();
}

QString RcpVenues::fileName(const QString &venue) {
    return RcpRules::gameTypeFile(venue + " songs " + QDate::currentDate().toString(Qt::ISODate));
}

void RcpVenues::save(const QString &venue, const QString &to) {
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
    const QString id = m_client->request("MEDIA EXPORT " + RcpLine::quote(name), [this, path](const RcpMessage &m) {
        const QJsonObject list = m.json();
        if (!m.ok() || list.value("format").toString() != "ovdj-songs") {
            emit toast(m.code == 503 ? tr("Not saved: the server is still reading its music folder. Try again in a moment.")
                       : m.code == 400 || m.code == 403 ? tr("Not saved: the server is too old for this")
                                       : tr("Not saved: %1").arg(RcpRules::refusalReason(m.head)));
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
