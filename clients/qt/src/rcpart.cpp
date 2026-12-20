#include "rcpart.h"
#include "rcprules.h"

#include <QPainter>
#include <QPainterPath>
#include <QUrl>
#include <cmath>

static QColor hsl(int h, double s, double l, double a = 1) {
    QColor c = QColor::fromHslF((h % 360) / 360.0, s, l);
    c.setAlphaF(a);
    return c;
}

/// An elliptic spot as CSS's radial-gradient(rx ry at x y, color, transparent 70%).
static void spot(QPainter &p, QPointF at, double rx, double ry, const QColor &c) {
    p.save();
    p.translate(at);
    p.scale(1, ry / rx);
    QRadialGradient g(QPointF(0, 0), rx);
    QColor t = c;
    t.setAlphaF(0);
    g.setColorAt(0, c);
    g.setColorAt(0.7, t);
    g.setColorAt(1, t);
    p.fillRect(QRectF(-rx, -rx, 2 * rx, 2 * rx), g);
    p.restore();
}

QImage RcpArtProvider::cover(const QString &clip, int side, int radius, bool gray) {
    // the same numbers as art() in clients/rcp-web/app.js
    const quint32 h = RcpRules::hash(clip);
    const int a = h % 360, b = (a + 40 + (h >> 9) % 140) % 360, x = 20 + (h >> 3) % 60, y = 15 + (h >> 6) % 50;
    const int scale = 2; // drawn at twice the size, for sharp edges on a scaled screen
    QImage img(side * scale, side * scale, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);
    p.scale(scale, scale);
    if (radius > 0) {
        QPainterPath round;
        round.addRoundedRect(QRectF(0, 0, side, side), radius, radius);
        p.setClipPath(round);
    }
    const double w = side, deg = (h % 180) * M_PI / 180;
    const QPointF dir(std::sin(deg), -std::cos(deg));
    const double len = std::abs(w * std::sin(deg)) + std::abs(w * std::cos(deg));
    const QPointF c(w / 2, w / 2);
    QLinearGradient lg(c - dir * len / 2, c + dir * len / 2);
    lg.setColorAt(0, hsl(a, .45, .22));
    lg.setColorAt(1, hsl(b, .40, .10));
    p.fillRect(QRectF(0, 0, w, w), lg);
    p.setCompositionMode(QPainter::CompositionMode_SourceOver);
    spot(p, QPointF(w * (100 - x) / 100, w * (100 - y / 2.0) / 100), 60, 46, hsl(b, .60, .45));
    spot(p, QPointF(w * x / 100, w * y / 100), 30, 26, hsl(a, .90, .85));
    p.end();
    if (gray) // grayscale(1) brightness(.75), as the web screen
        for (int yy = 0; yy < img.height(); ++yy) {
            auto *line = reinterpret_cast<QRgb *>(img.scanLine(yy));
            for (int xx = 0; xx < img.width(); ++xx) {
                const int v = qGray(line[xx]) * 3 / 4;
                line[xx] = qRgba(v, v, v, qAlpha(line[xx]));
            }
        }
    return img;
}

QImage RcpArtProvider::requestImage(const QString &id, QSize *size, const QSize &) {
    const int side = qBound(8, id.section('/', 0, 0).toInt(), 512);
    const QImage img = cover(QUrl::fromPercentEncoding(id.section('/', 3).toUtf8()), side, id.section('/', 1, 1).toInt(), id.section('/', 2, 2) == "1");
    if (size)
        *size = img.size();
    return img;
}

QImage RcpCrestProvider::crest(const QString &code, bool away, int side) {
    const int hue = RcpRules::hash(code) % 360, scale = 2;
    QImage img(side * scale, side * scale, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);
    p.scale(side * scale / 44.0, side * scale / 44.0); // the web screen's 44 × 44 drawing
    QPainterPath shape;
    if (away)
        shape.addEllipse(QPointF(22, 22), 20, 20);
    else {
        shape.moveTo(22, 2);
        shape.lineTo(39, 8);
        shape.lineTo(39, 21);
        shape.cubicTo(39, 31, 31.5, 38, 22, 42);
        shape.cubicTo(12.5, 38, 5, 31, 5, 21);
        shape.lineTo(5, 8);
        shape.closeSubpath();
    }
    p.setPen(QPen(hsl(hue, .55, .72), 2));
    p.setBrush(hsl(hue, .50, .30));
    p.drawPath(shape);
    QFont f("Barlow");
    f.setPixelSize(17);
    f.setWeight(QFont::Bold);
    p.setFont(f);
    p.setPen(QColor("#f3f7f8"));
    p.drawText(QRectF(0, 8, 44, 26), Qt::AlignHCenter | Qt::AlignVCenter, code.isEmpty() ? QString("?") : code.left(1));
    return img;
}

QImage RcpCrestProvider::requestImage(const QString &id, QSize *size, const QSize &requested) {
    const int side = requested.width() > 0 ? requested.width() / 2 : 44;
    const QImage img = crest(QUrl::fromPercentEncoding(id.section('/', 1).toUtf8()), id.section('/', 0, 0) == "away", side);
    if (size)
        *size = img.size();
    return img;
}

QImage RcpBackgroundProvider::requestImage(const QString &id, QSize *size, const QSize &) {
    QImage img(":/rcp/bg-arena.jpg");
    if (id == "light") { // grayscale(1) contrast(.7): the faint hint of Solarized light
        img = img.convertToFormat(QImage::Format_RGB32);
        for (int y = 0; y < img.height(); ++y) {
            auto *line = reinterpret_cast<QRgb *>(img.scanLine(y));
            for (int x = 0; x < img.width(); ++x) {
                const int v = qBound(0, int(128 + (qGray(line[x]) - 128) * 0.7), 255);
                line[x] = qRgb(v, v, v);
            }
        }
    }
    if (size)
        *size = img.size();
    return img;
}
