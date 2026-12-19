#pragma once
// Pictures drawn for the views: made-up cover art from a title, and slot photos toned to a colour.

#include <QQuickImageProvider>

/// image://cover/<percent-encoded title>[?played]: the same title always gives the same cover (as in the web client).
class CoverProvider : public QQuickImageProvider {
public:
    CoverProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
    static QImage cover(const QString &title, int px, bool played);
};

/// image://photo/<name>/<rrggbb>: a slot photo as a monochrome picture in that colour.
class PhotoProvider : public QQuickImageProvider {
public:
    PhotoProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
    static QImage photo(const QString &name, const QColor &tint, int width);
};
