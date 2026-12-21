#pragma once
// Pictures for the RCP In-game screen (DC-23): the server has no cover art and no team logos yet, so each song gets
// an abstract picture of its own and each team a crest in a colour of its own, the same as on the web screen.
//   image://rcpart/<size>/<radius>/<0|1>/<clip>   the song's cover, <size> px square, rounded; 1: gray (played already)
//   image://rcpcrest/<home|away>/<code>
//   image://rcpbg/<dark|light>                     the arena picture; light: a gray, flat version for Solarized light
// Drawn here rather than with shader effects, so they show with every scene graph backend (also the tests' software one).

#include <QQuickImageProvider>

class RcpArtProvider : public QQuickImageProvider {
public:
    RcpArtProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
    /// The cover of a clip, `side` px square.
    static QImage cover(const QString &clip, int side, int radius = 0, bool gray = false);
};

class RcpBackgroundProvider : public QQuickImageProvider {
public:
    RcpBackgroundProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
};

class RcpCrestProvider : public QQuickImageProvider {
public:
    RcpCrestProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
    static QImage crest(const QString &code, bool away, int side);
};
