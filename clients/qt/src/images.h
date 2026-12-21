#pragma once
// Pictures drawn for the views: made-up cover art from a title.

#include <QQuickImageProvider>

/// image://cover/<percent-encoded title>[?played]: the same title always gives the same cover (as in the old web client).
class CoverProvider : public QQuickImageProvider {
public:
    CoverProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
    static QImage cover(const QString &title, int px, bool played);
};
