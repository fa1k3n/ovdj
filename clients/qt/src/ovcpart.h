#pragma once
// Pictures for the OVCP screens (DC-23): a song's cover is its real one when the server gives one (a Spotify track's
// album art, #82) and it has been fetched (ArtCache); else an abstract picture of its own. The server has no team
// logos, so each team gets a crest in a colour of its own, the same as on the web screen.
//   image://ovcpart/<size>/<radius>[-left|-down|-corner]/<0|1>/<clip>[/<art>]   the song's cover, <size> px square, rounded; 1: gray
//                                                          (played already); <art>: the real cover's address
//   image://ovcpcrest/<home|away>/<code>
//   image://ovcpbg/<dark|light>/<sport>             the sport's arena (#441); light: lightened, for dark words over it
// Drawn here rather than with shader effects, so they show with every scene graph backend (also the tests' software one).

#include <QColor>
#include <QHash>
#include <QImage>
#include <QMutex>
#include <QObject>
#include <QQuickImageProvider>
#include <QSet>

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

class OvcpArtProvider : public QQuickImageProvider {
public:
    OvcpArtProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
    /// The cover of a clip, `side` px square: `real` when given (cropped to a square), else made up from its name.
    static QImage cover(const QString &clip, int side, int radius = 0, bool gray = false, const QImage &real = {});
    /// The same, going out softly to the `left`, `down` or both (`corner`), into what is behind it.
    static QImage soft(QImage cover, const QString &to);
    /// Its middle as a strip, .69 as high as wide, for a lane's pad in Media (#181): it comes in from the left, and its
    /// right corners are round.
    static QImage strip(const QImage &cover, int radius);
};

class OvcpBackgroundProvider : public QQuickImageProvider {
public:
    OvcpBackgroundProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
};

/// Where a song comes from (#134): image://ovcpmark/spotify|folder/<size>/<rrggbb>, the folder in that colour. An image, as
/// shapes draw outside a list's edge.
class OvcpMarkProvider : public QQuickImageProvider {
public:
    OvcpMarkProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    static QImage mark(const QString &kind, int side, const QColor &color);
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
};

/// A pictogram's strokes (ovcpicons.js) on their 24 × 24 grid: image://ovcpicon/<px>/<stroke>/<aarrggbb>/<path>. An image too:
/// a Shape is drawn outside a scrolled list, over what lies there, and stays (#219).
class OvcpIconProvider : public QQuickImageProvider {
public:
    OvcpIconProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
};

class OvcpCrestProvider : public QQuickImageProvider {
public:
    OvcpCrestProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
    static QImage crest(const QString &code, bool away, int side);
};
