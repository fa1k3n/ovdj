#include "deckgreet.h"

#include "deckrender.h"

#include <QPainter>
#include <QRadialGradient>
#include <array>
#include <cmath>

namespace Deck {
namespace {

constexpr double Tau = 2 * M_PI;
/// The room between two keys, in the pixels of the key's own picture: as wide as on the decks, about.
constexpr double GapPx = 36;
/// When the first column begins to turn into its shortcuts, how much later the last one does, and how long each takes.
constexpr double TurnAt = 1.15, TurnSpread = 0.3, TurnTakes = 0.2;
static_assert(TurnAt + TurnSpread + TurnTakes <= GreetSeconds + 1e-9);

double clamp01(double x) { return std::clamp(x, 0.0, 1.0); }
double lerp(double a, double b, double q) { return a + (b - a) * q; }
/// 0 before a, 1 after b, softly between them.
double at(double t, double a, double b) {
    const double x = clamp01((t - a) / (b - a));
    return x * x * (3 - 2 * x);
}

const QColor Ink(238, 243, 244), Rec(10, 21, 25), Ball(240, 106, 58);

// each is drawn round 0,0, its middle, as in splashart.js; the puck is lighter, or it would not be seen on a dark key
void puck(QPainter &p, double t) {
    const double r = 34, f = .56, h = 15, n = t * 7;
    p.setPen(QPen(QColor(120, 132, 140), 2));
    p.setBrush(QColor(44, 50, 55));
    p.drawEllipse(QPointF(0, h / 2), r, r * f);
    p.setPen(Qt::NoPen);
    p.setBrush(QColor(44, 50, 55));
    p.drawRect(QRectF(-r, -h / 2, 2 * r, h));
    p.drawEllipse(QPointF(0, h / 2 - 1), r, r * f);
    p.setPen(QPen(QColor(120, 132, 140), 1.6, Qt::SolidLine, Qt::RoundCap));
    for (int i = 0; i < 26; ++i) {
        const double a = n + i * Tau / 26, s = std::sin(a);
        if (s > .05)
            p.drawLine(QPointF(std::cos(a) * r, s * r * f - h / 2 + 3), QPointF(std::cos(a) * r, s * r * f + h / 2 - 3));
    }
    p.setPen(QPen(QColor(176, 188, 195), 2.4));
    p.setBrush(QColor(62, 70, 76));
    p.drawEllipse(QPointF(0, -h / 2), r, r * f);
}

void ball(QPainter &p, double t) {
    const double r = 22;
    p.setPen(QPen(QColor(150, 54, 24), 2));
    p.setBrush(Ball);
    p.drawEllipse(QPointF(0, 0), r, r);
    QRadialGradient g(QPointF(0, 0), r, QPointF(-r * .35, -r * .4));
    g.setColorAt(0, QColor(255, 214, 190, 190));
    g.setColorAt(.45, QColor(255, 190, 160, 20));
    g.setColorAt(1, QColor(110, 30, 8, 140));
    p.setPen(Qt::NoPen);
    p.setBrush(g);
    p.drawEllipse(QPointF(0, 0), r - 1, r - 1);
    for (int i = 0; i < 9; ++i)
        for (int j = -1; j <= 1; ++j) {
            const double lon = t * 4 + i * Tau / 9 + j * .35, lat = j * .75, z = std::cos(lat) * std::cos(lon);
            if (z <= .15)
                continue;
            p.setBrush(QColor(130, 42, 14, int(153 * z)));
            const double d = r * .055 * z + .5;
            p.drawEllipse(QPointF(std::cos(lat) * std::sin(lon) * r * .93, std::sin(lat) * r * .93), d, d);
        }
}

/// A figure skate from the side; it comes from the right, so its toe is to the left.
void skate(QPainter &p, double) {
    static const QPainterPath blade = parsePath("M-34 -5L30 -5L33 -10L37 -8L35 -5L37 -3L33 -1Q0 2.5 -32 -1Z"),
                              posts = parsePath("M-25 -5L-17 -5L-14.6 -15L-27.4 -15ZM8.5 -5L19.5 -5L22.8 -15L5.2 -15Z"),
                              boot = parsePath("M-28 -23C-31 -35 -23 -46 -24 -58L-27 -78Q-13 -84 2 -79L3 -54C6 -43 16 -39 25 -35C36 -31 37 -22 32 -17L-10 -20Z"),
                              sole = parsePath("M-29 -24L-10 -21L33 -18L32 -14L-8 -15L-12 -13L-28 -13Z"),
                              laces = parsePath("M-8 -69L1 -73M-8 -61L1 -65M-7 -53L2 -57M-2 -45L7 -49M6 -39L15 -43");
    p.save();
    p.scale(-1, 1);
    p.translate(0, 40);
    const QPen edge(Rec, 3, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
    p.setPen(edge);
    p.setBrush(QColor(176, 196, 202));
    p.drawPath(blade);
    p.drawPath(posts);
    p.setBrush(Ink);
    p.drawPath(boot);
    p.setPen(Qt::NoPen);
    p.setBrush(QColor(120, 82, 58));
    p.drawPath(sole);
    p.setBrush(Qt::NoBrush);
    p.setPen(QPen(QColor(94, 150, 152), 2, Qt::SolidLine, Qt::RoundCap));
    p.drawPath(laces);
    p.restore();
}

struct Item {
    void (*draw)(QPainter &, double);
    /// Where it comes from and stands in the middle, in degrees (0 is right, 90 below); when it sets off.
    double from, slot, at;
    /// The groove it becomes: how far out in the record, and its colour.
    double groove;
    QColor color;
};
const std::array<Item, 3> Items{{{puck, 180, 150, 0, .78, QColor(126, 140, 147)},
                                 {skate, 0, 30, .06, .6, QColor(190, 208, 213)},
                                 {ball, 270, 270, .12, .42, Ball}}};
constexpr double Takes = .46;

/// The whole picture, behind the keys and the gaps.
void draw(QPainter &p, double t, const QSizeF &s, bool small, bool onKey) {
    const QPointF mid(s.width() / 2, s.height() / 2);
    // on a small deck the record goes out over the edges above and below, so that it fills the keys
    const double R = small ? s.width() / 2 : s.height() * .48, unit = std::max(s.height() / 214, 1.6);
    const double turned = 360 * at(t, .3, 1.2), sink = at(t, .5, .74);

    if (const double disc = at(t, .42, .7); disc > 0) {
        const double r = R * lerp(.55, 1, disc);
        p.setOpacity(disc);
        p.setPen(QPen(Ink, R * .05));
        p.setBrush(Rec);
        p.drawEllipse(mid, r - R * .025, r - R * .025);
        p.setBrush(Qt::NoBrush);
        for (const Item &it : Items) {
            const double g = r * it.groove, len = lerp(60, 150, at(t, .6, .9));
            p.setPen(QPen(it.color, R * .05, Qt::SolidLine, Qt::RoundCap));
            // QPainter counts degrees anticlockwise
            p.drawArc(QRectF(mid.x() - g, mid.y() - g, 2 * g, 2 * g), int(-(it.slot + turned) * 16), int(len * 16));
        }
        p.setPen(Qt::NoPen);
        p.setBrush(Ink);
        // where the middle is a key, the label is seen whole on it
        const double label = onKey ? std::min(r * .24, Size * .4) : r * .24;
        p.drawEllipse(mid, label, label);
        p.setBrush(Rec);
        p.drawEllipse(mid, label * .17, label * .17);
        p.setOpacity(1);
    }
    const double gone = at(t, .62, .76);
    if (gone >= 1)
        return;
    for (const Item &it : Items) {
        if (t < it.at)
            continue;
        const double w = 1 - clamp01((t - it.at) / Takes), away = w * w;
        const double rad = (lerp(it.slot, it.from, away) + turned) * Tau / 360;
        const double edge = std::abs(std::cos(it.from * Tau / 360)) > .5 ? s.width() / 2 : s.height() / 2;
        const double r = lerp(unit * 44, R * it.groove, sink) + away * (edge + unit * 10);
        p.save();
        p.setOpacity(1 - gone);
        p.translate(mid + QPointF(std::cos(rad), std::sin(rad)) * r);
        const double size = unit * lerp(1, .3, sink);
        p.scale(size, size);
        it.draw(p, t);
        p.restore();
    }
}

} // namespace

QList<QImage> greeting(const Model &deck, double t, const QString &skin, const QList<QImage> &keys) {
    const double pitch = Size + (deck.px ? GapPx * Size / deck.px : 0);
    const QSizeF whole(deck.cols * pitch - (pitch - Size), deck.rows * pitch - (pitch - Size));
    const QColor bg = skinColor(skin, "bg");
    QList<QImage> out;
    for (int k = 0; k < deck.keys(); ++k) {
        const int col = k % deck.cols, row = k / deck.cols;
        const double begins = TurnAt + (deck.cols > 1 ? TurnSpread * col / (deck.cols - 1) : 0), q = clamp01((t - begins) / TurnTakes);
        if (q >= 1) {
            out << keys.value(k);
            continue;
        }
        QImage img(Size, Size, QImage::Format_RGB32);
        img.fill(bg);
        QPainter p(&img);
        p.setRenderHint(QPainter::Antialiasing);
        p.setRenderHint(QPainter::SmoothPixmapTransform);
        // the key turns about its middle: narrower until it is seen from the side, then its other face
        const double wide = std::abs(std::cos(q * M_PI));
        p.translate(Size / 2., 0);
        p.scale(std::max(wide, .001), 1);
        p.translate(-Size / 2., 0);
        if (q < .5) {
            p.setClipRect(0, 0, Size, Size);
            p.translate(-col * pitch, -row * pitch);
            draw(p, t, whole, deck.keys() <= 15, deck.cols % 2 && deck.rows % 2);
        } else {
            p.drawImage(0, 0, keys.value(k));
        }
        p.end();
        out << img;
    }
    return out;
}

} // namespace Deck
