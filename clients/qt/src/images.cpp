#include "images.h"

#include <QPainter>
#include <QPainterPath>
#include <QUrl>

QImage CoverProvider::requestImage(const QString &id, QSize *size, const QSize &requested) {
    const bool played = id.endsWith("?played");
    const QString title = QUrl::fromPercentEncoding((played ? id.chopped(7) : id).toUtf8());
    const int px = requested.width() > 0 ? requested.width() : 96;
    QImage img = cover(title, px, played);
    if (size)
        *size = img.size();
    return img;
}

QImage CoverProvider::cover(const QString &title, int px, bool played) {
    // FNV-1a over the title, as coverURI() in clients/web/app.js
    quint32 h = 2166136261u;
    for (int k = 0; k < title.size(); ++k) {
        const QChar c = title.at(k);
        h ^= c.unicode();
        h *= 16777619u;
        if (c.isHighSurrogate())
            ++k;
    }
    const int a = h % 360, b = (a + 40 + (h >> 9) % 140) % 360, kind = (h >> 3) % 4;
    const int l1 = 28 + (h >> 12) % 22, l2 = 48 + (h >> 16) % 22;
    const QColor c1 = QColor::fromHslF(a / 360.0, 0.32, l1 / 100.0);
    const QColor c2 = QColor::fromHslF(b / 360.0, 0.38, l2 / 100.0);
    const QColor c3 = QColor::fromHslF(((a + 180) % 360) / 360.0, 0.30, (80 - int((h >> 20) % 15)) / 100.0);

    QImage img(px, px, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);
    p.scale(px / 100.0, px / 100.0);
    QPainterPath clip;
    clip.addRoundedRect(0, 0, 100, 100, 8, 8);
    p.setClipPath(clip);
    QLinearGradient g(0, 0, 100, 100);
    g.setColorAt(0, c1);
    g.setColorAt(1, c2);
    p.fillRect(0, 0, 100, 100, g);
    p.setPen(Qt::NoPen);
    switch (kind) {
    case 0:
        p.setOpacity(0.85);
        p.setBrush(c3);
        p.drawEllipse(QPointF(30 + (h >> 5) % 40, 35 + (h >> 7) % 30), 22 + (h >> 11) % 14, 22 + (h >> 11) % 14);
        break;
    case 1:
        p.setOpacity(0.5);
        p.translate(50, 50);
        p.rotate(35);
        p.translate(-50, -50);
        for (int i = 0; i < 6; ++i)
            p.fillRect(QRectF(-40 + i * 22, -10, 10, 140), c3);
        break;
    case 2:
        p.setBrush(c3);
        p.drawEllipse(QPointF(50, 62), 22, 22);
        p.fillRect(QRectF(0, 62, 100, 38), c1);
        break;
    default:
        p.setBrush(Qt::NoBrush);
        for (int i = 0; i < 4; ++i) {
            const double r = 38 - i * 10;
            p.setPen(QPen(i % 2 ? c3 : c1, 6));
            p.drawEllipse(QPointF(50, 50), r, r);
        }
    }
    p.end();
    if (played) {
        QImage gray = img.convertToFormat(QImage::Format_Grayscale8).convertToFormat(QImage::Format_ARGB32_Premultiplied);
        return gray;
    }
    return img;
}

QImage PhotoProvider::requestImage(const QString &id, QSize *size, const QSize &requested) {
    const QString name = id.section('/', 0, 0);
    const QColor tint("#" + id.section('/', 1, 1).left(6));
    QImage img = photo(name, tint.isValid() ? tint : QColor("#808080"), requested.width() > 0 ? requested.width() : 480);
    if (size)
        *size = img.size();
    return img;
}

QImage PhotoProvider::photo(const QString &name, const QColor &tint, int width) {
    static const QStringList known{"home", "away", "pause", "pen", "pp", "int"};
    if (!known.contains(name))
        return {};
    QImage src(":/photos/" + name + ".jpg");
    if (src.isNull())
        return {};
    QImage img = src.scaledToWidth(width, Qt::SmoothTransformation).convertToFormat(QImage::Format_RGB32);
    // keep the photo's lightness, take the colour's hue: the luminosity blend of the web client
    for (int y = 0; y < img.height(); ++y) {
        auto *line = reinterpret_cast<QRgb *>(img.scanLine(y));
        for (int x = 0; x < img.width(); ++x) {
            const double l = qGray(line[x]) / 255.0, k = 0.25 + 1.1 * l;
            line[x] = qRgb(qMin(255, int(tint.red() * k)), qMin(255, int(tint.green() * k)), qMin(255, int(tint.blue() * k)));
        }
    }
    return img;
}
