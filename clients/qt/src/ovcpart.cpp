#include "ovcpart.h"
#include "deckrender.h"
#include "ovcprules.h"

#include <array>
#include <QNetworkAccessManager>
#include <QNetworkReply>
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

/// grayscale(1) brightness(.75), as the web screen: a song played already.
static void grayed(QImage &img) {
    for (int yy = 0; yy < img.height(); ++yy) {
        auto *line = reinterpret_cast<QRgb *>(img.scanLine(yy));
        for (int xx = 0; xx < img.width(); ++xx) {
            const int v = qGray(line[xx]) * 3 / 4;
            line[xx] = qRgba(v, v, v, qAlpha(line[xx]));
        }
    }
}

ArtCache *ArtCache::instance() {
    static ArtCache cache;
    return &cache;
}

bool ArtCache::ready(const QString &url) {
    {
        QMutexLocker l(&m_lock);
        if (m_images.contains(url))
            return true;
        if (url.isEmpty() || m_asked.contains(url))
            return false;
        m_asked.insert(url);
    }
    if (url.startsWith("data:")) {
        // data:image/png;base64,…: here at once, but told later, as a fetched one is (ready() runs inside bindings)
        const QByteArray data = QByteArray::fromBase64(url.section(',', 1).toLatin1());
        const QImage img = QImage::fromData(data);
        QMetaObject::invokeMethod(this, [this, url, img] { keep(url, img); }, Qt::QueuedConnection);
        return false;
    }
    if (!m_net)
        m_net = new QNetworkAccessManager(this);
    QNetworkRequest req{QUrl(url)};
    req.setTransferTimeout(15000);
    QNetworkReply *r = m_net->get(req);
    connect(r, &QNetworkReply::finished, this, [this, r, url] {
        r->deleteLater();
        if (r->error() != QNetworkReply::NoError) {
            qWarning("cover %s: %s", qPrintable(url), qPrintable(r->errorString()));
            return; // not asked again until the app starts again: the made-up cover stays
        }
        keep(url, QImage::fromData(r->readAll()));
    });
    return false;
}

void ArtCache::put(const QString &url, const QByteArray &data) {
    const int most = 640;
    const QImage img = QImage::fromData(data);
    keep(url, img.width() > most || img.height() > most ? img.scaled(most, most, Qt::KeepAspectRatio, Qt::SmoothTransformation) : img);
}

void ArtCache::keep(const QString &url, const QImage &img) {
    if (img.isNull())
        return;
    {
        QMutexLocker l(&m_lock);
        m_images.insert(url, img);
    }
    ++m_rev;
    emit changed();
}

QImage ArtCache::image(const QString &url) const {
    QMutexLocker l(&m_lock);
    return m_images.value(url);
}

QImage OvcpArtProvider::cover(const QString &clip, int side, int radius, bool gray, const QImage &real) {
    // the same numbers as art() in clients/ovcp-web/app.js
    const quint32 h = OvcpRules::hash(clip);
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
    if (!real.isNull()) {
        // the real cover, its middle square filling the cover
        const QImage sq = real.scaled(side * scale, side * scale, Qt::KeepAspectRatioByExpanding, Qt::SmoothTransformation);
        p.resetTransform();
        if (radius > 0) {
            QPainterPath round;
            round.addRoundedRect(QRectF(0, 0, side * scale, side * scale), radius * scale, radius * scale);
            p.setClipPath(round);
        }
        p.drawImage(QPointF(-(sq.width() - side * scale) / 2.0, -(sq.height() - side * scale) / 2.0), sq);
        p.end();
        if (gray)
            grayed(img);
        return img;
    }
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
    if (gray)
        grayed(img);
    return img;
}

QImage OvcpArtProvider::soft(QImage img, const QString &to) {
    if (to == "corner") { // left, and under the words at the bottom
        img = soft(soft(img, "left"), "down");
        return img;
    }
    const bool left = to == "left";
    if (!left && to != "down")
        return img;
    QLinearGradient g(0, 0, left ? img.width() : 0, left ? 0 : img.height());
    for (const auto &[at, a] : left ? QList<std::pair<double, int>>{{0, 0}, {.2, 40}, {.45, 150}, {.75, 255}, {1, 255}}
                                    : QList<std::pair<double, int>>{{0, 255}, {.35, 255}, {.62, 130}, {.82, 40}, {.96, 0}, {1, 0}})
        g.setColorAt(at, QColor(0, 0, 0, a));
    QPainter p(&img);
    p.setCompositionMode(QPainter::CompositionMode_DestinationIn);
    p.fillRect(img.rect(), g);
    return img;
}

QImage OvcpArtProvider::strip(const QImage &cover, int radius) {
    const int w = cover.width(), h = qRound(w * .69);
    QImage img(w, h, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);
    QPainterPath round;
    round.addRoundedRect(QRectF(-2 * radius, 0, w + 2 * radius, h), 2 * radius, 2 * radius); // drawn at twice the size
    p.setClipPath(round);
    p.drawImage(0, (h - cover.height()) / 2, cover);
    p.end();
    QLinearGradient g(0, 0, w, 0);
    g.setColorAt(0, QColor(0, 0, 0, 0));
    g.setColorAt(.75, QColor(0, 0, 0, 204));
    g.setColorAt(1, QColor(0, 0, 0, 255));
    QPainter fade(&img);
    fade.setCompositionMode(QPainter::CompositionMode_DestinationIn);
    fade.fillRect(img.rect(), g);
    return img;
}

QImage OvcpArtProvider::requestImage(const QString &id, QSize *size, const QSize &) {
    const int side = qBound(8, id.section('/', 0, 0).toInt(), 512);
    const QString art = QUrl::fromPercentEncoding(id.section('/', 4, 4).toUtf8());
    const QString edge = id.section('/', 1, 1);
    const int radius = edge.section('-', 0, 0).toInt();
    const QString to = edge.section('-', 1, 1);
    const QImage whole = cover(QUrl::fromPercentEncoding(id.section('/', 3, 3).toUtf8()), side, to == "pad" ? 0 : radius, id.section('/', 2, 2) == "1",
                               art.isEmpty() ? QImage() : ArtCache::instance()->image(art));
    const QImage img = to == "pad" ? strip(whole, radius) : soft(whole, to);
    if (size)
        *size = img.size();
    return img;
}

QImage OvcpCrestProvider::crest(const QString &code, bool away, int side) {
    const int hue = OvcpRules::hash(code) % 360, scale = 2;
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

QImage OvcpMarkProvider::mark(const QString &kind, int side, const QColor &color) {
    QImage img(side * 2, side * 2, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);
    p.scale(side * 2 / 24.0, side * 2 / 24.0);
    if (kind == "venue") { // an arena: a roof over a house
        p.setPen(QPen(color, 2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        QPainterPath roof(QPointF(3, 11));
        roof.quadTo(QPointF(12, 1), QPointF(21, 11));
        p.drawPath(roof);
        p.drawPolyline(QPolygonF({{4.5, 11}, {4.5, 19.5}, {19.5, 19.5}, {19.5, 11}}));
        p.drawPolyline(QPolygonF({{10, 19.5}, {10, 14.5}, {14, 14.5}, {14, 19.5}}));
        return img;
    }
    if (kind != "spotify") {
        p.setPen(QPen(color, 2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.drawPolygon(QPolygonF({{3.5, 6.5}, {9.5, 6.5}, {11.5, 8.5}, {20.5, 8.5}, {20.5, 18.5}, {3.5, 18.5}}));
        return img;
    }
    p.setPen(Qt::NoPen);
    p.setBrush(QColor("#1ed760"));
    p.drawEllipse(QPointF(12, 12), 12, 12);
    p.setBrush(Qt::NoBrush);
    const struct {
        double width;
        QPointF a, b, c, d;
    } waves[] = {{2.5, {5.4, 8.4}, {10, 7.1}, {15, 7.6}, {18.8, 9.8}}, {2.2, {6.1, 12.3}, {10, 11.2}, {14.1, 11.7}, {17.3, 13.5}}, {1.9, {6.8, 15.9}, {10, 15}, {13.3, 15.4}, {15.9, 16.9}}};
    for (const auto &w : waves) {
        QPainterPath arc(w.a);
        arc.cubicTo(w.b, w.c, w.d);
        p.setPen(QPen(QColor("#0b1a20"), w.width, Qt::SolidLine, Qt::RoundCap));
        p.drawPath(arc);
    }
    return img;
}

QImage OvcpMarkProvider::requestImage(const QString &id, QSize *size, const QSize &) {
    const QImage img = mark(id.section('/', 0, 0), qBound(8, id.section('/', 1, 1).toInt(), 64), QColor("#" + id.section('/', 2, 2)));
    if (size)
        *size = img.size();
    return img;
}

QImage OvcpIconProvider::requestImage(const QString &id, QSize *size, const QSize &) {
    const int side = qBound(1, id.section('/', 0, 0).toInt(), 512);
    QImage img(side, side, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);
    p.scale(side / 24.0, side / 24.0);
    p.setPen(QPen(QColor("#" + id.section('/', 2, 2)), id.section('/', 1, 1).toDouble(), Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p.drawPath(Deck::parsePath(QUrl::fromPercentEncoding(id.section('/', 3).toUtf8())));
    if (size)
        *size = img.size();
    return img;
}

QImage OvcpCrestProvider::requestImage(const QString &id, QSize *size, const QSize &requested) {
    const int side = requested.width() > 0 ? requested.width() / 2 : 44;
    const QImage img = crest(QUrl::fromPercentEncoding(id.section('/', 1).toUtf8()), id.section('/', 0, 0) == "away", side);
    if (size)
        *size = img.size();
    return img;
}

static constexpr const char *LightArenaDark = "#e1ddcf", *LightArenaLight = "#fffaec";

QImage OvcpBackgroundProvider::requestImage(const QString &id, QSize *size, const QSize &) {
    QImage img(":/ovcp/bg/" + id.section('/', 1) + ".jpg");
    if (id.section('/', 0, 0) == "light") {
        // The arena in daylight (#417): its light and dark parts between two warm light tones, with a little of its own colour. The
        // darker one is light enough for the look's palest words (4.5:1, DC-10).
        img = img.convertToFormat(QImage::Format_RGB32);
        std::array<int, 256> many{};
        for (int y = 0; y < img.height(); ++y) {
            const auto *line = reinterpret_cast<const QRgb *>(img.constScanLine(y));
            for (int x = 0; x < img.width(); ++x)
                ++many[qGray(line[x])];
        }
        // from the darkest to the lightest of it, but for the last hundredths
        const auto part = [&](double of) {
            double n = of * img.width() * img.height();
            int v = 0;
            while (v < 255 && (n -= many[v]) > 0)
                ++v;
            return v;
        };
        const int low = part(.02), high = std::max(low + 1, part(.98));
        const QColor dark(LightArenaDark), light(LightArenaLight);
        for (int y = 0; y < img.height(); ++y) {
            auto *line = reinterpret_cast<QRgb *>(img.scanLine(y));
            for (int x = 0; x < img.width(); ++x) {
                const int gray = qGray(line[x]);
                const double t = qBound(0.0, double(gray - low) / (high - low), 1.0);
                const auto to = [&](int d, int l, int own) { return qBound(d - 6, int(d + (l - d) * t + (own - gray) * .12), 255); };
                line[x] = qRgb(to(dark.red(), light.red(), qRed(line[x])), to(dark.green(), light.green(), qGreen(line[x])), to(dark.blue(), light.blue(), qBlue(line[x])));
            }
        }
    }
    if (size)
        *size = img.size();
    return img;
}
