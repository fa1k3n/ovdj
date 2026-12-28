#pragma once
// The songs' real covers for the pages (#82): which are here, and asking for those that are not. A file's comes from the server
// (`THUMBNAIL`), any other from its own address (ArtCache).

#include <QHash>
#include <QImage>
#include <QMutex>
#include <QObject>
#include <QSet>

class OvcpClient;
class QNetworkAccessManager;

/// The real covers (#82), fetched once each from their address (`https://…`, or a `data:` one), on the GUI thread;
/// read from any thread (the image providers run on QML's loader threads).
class ArtCache : public QObject {
    Q_OBJECT
public:
    static ArtCache *instance();
    /// Whether the cover at this address is here; the first call asks for it. GUI thread only.
    bool ready(const QString &url);
    /// A cover that came another way (`THUMBNAIL`, a file's), kept under this address, no larger than it is shown.
    void put(const QString &url, const QByteArray &data);
    /// The cover at this address, or a null image. Any thread.
    QImage image(const QString &url) const;
    /// Goes up each time a cover comes in.
    int rev() const { return m_rev; }
signals:
    void changed();

private:
    void keep(const QString &url, const QImage &img);
    QNetworkAccessManager *m_net = nullptr;
    mutable QMutex m_lock;
    QHash<QString, QImage> m_images;
    QSet<QString> m_asked;
    int m_rev = 0;
};

class Covers : public QObject {
    Q_OBJECT
    /// Goes up each time one has come, for bindings that use ready().
    Q_PROPERTY(int rev READ rev NOTIFY changed)
public:
    explicit Covers(OvcpClient *client, QObject *parent = nullptr);
    /// Whether the cover at this address (OvcpClient::trackArt) is here; the first call asks for it.
    Q_INVOKABLE bool ready(const QString &url);
    int rev() const;

signals:
    void changed();

private:
    OvcpClient *m_client;
    QSet<QString> m_asked; // the files' that have been asked for
};
