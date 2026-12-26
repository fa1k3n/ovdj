#include "levelmeter.h"
#include "ovcpclient.h"

#include <QDateTime>
#include <QPainter>
#include <QPainterPath>
#include <cmath>

LevelMeter::LevelMeter(QQuickItem *parent) : QQuickPaintedItem(parent) {
    setAntialiasing(true);
    m_timer.setInterval(Every);
    connect(&m_timer, &QTimer::timeout, this, [this] { tick(QDateTime::currentMSecsSinceEpoch()); });
    for (auto s : {&LevelMeter::lightChanged, &LevelMeter::targetChanged, &LevelMeter::levelChanged})
        connect(this, s, this, [this] { update(); });
}

QObject *LevelMeter::source() const { return m_client; }

void LevelMeter::setSource(QObject *client) {
    auto *c = qobject_cast<OvcpClient *>(client);
    if (c == m_client)
        return;
    if (m_client)
        disconnect(m_client, nullptr, this, nullptr);
    m_client = c;
    if (m_client) {
        m_client->listen(); // whatever page is first
        connect(m_client, &OvcpClient::connectedChanged, this, &LevelMeter::reset);
        connect(m_client, &OvcpClient::loudness, this, [this](int channel, double lufs, double peak) { hear(channel, lufs, peak, QDateTime::currentMSecsSinceEpoch()); });
    }
    reset();
    emit sourceChanged();
}

QString LevelMeter::text() const {
    if (std::isnan(m_lufs))
        return QString::fromUtf8("–");
    // a minus sign, not a dash
    return QString::number(m_lufs, 'f', 1).replace('-', QChar(0x2212));
}

void LevelMeter::setChannels(const QList<int> &channels) {
    if (channels == m_channels)
        return;
    m_channels = channels;
    m_each.removeIf([&](auto it) { return !m_channels.contains(it.key()); });
    emit channelChanged();
}

void LevelMeter::hear(int channel, double lufs, double peak, qint64 now) {
    if (m_channels.isEmpty() ? channel != m_channel : !m_channels.contains(channel))
        return;
    if (m_channels.isEmpty())
        m_each.clear(); // the channel may be another than before
    m_each[channel] = {lufs, peak, now};
    sum(now);
}

void LevelMeter::reset() {
    m_each.clear();
    m_timer.stop();
    m_lufs = qQNaN();
    m_peak = m_top = m_drawn = Low;
    emit levelChanged();
}

void LevelMeter::sum(qint64 now) {
    double lufs = qQNaN(), peak = qQNaN();
    if (m_each.size() == 1) {
        lufs = m_each.cbegin()->lufs;
        peak = m_each.cbegin()->peak;
    } else {
        // what sounds together adds up, as its energy
        double l = 0, p = 0;
        for (const Level &one : std::as_const(m_each)) {
            l += std::isnan(one.lufs) ? 0 : std::pow(10, one.lufs / 10);
            p += std::isnan(one.peak) ? 0 : std::pow(10, one.peak / 10);
        }
        lufs = l > 0 ? 10 * std::log10(l) : qQNaN();
        peak = p > 0 ? 10 * std::log10(p) : qQNaN();
    }
    m_lufs = lufs;
    m_peak = std::isnan(peak) ? Low : std::max(Low, peak);
    if (m_peak > Low && m_peak >= m_top) {
        m_top = m_peak;
        m_held = now + HoldMs;
    }
    m_drawn = std::max(m_peak, m_drawn - SmoothPerSec * std::max(qint64(0), now - m_last) / 1000.0);
    m_last = std::max(m_last, now);
    if (!m_timer.isActive() && (m_top > Low || !std::isnan(m_lufs)))
        m_timer.start();
    emit levelChanged();
}

void LevelMeter::tick(qint64 now) {
    if (m_each.removeIf([&](auto it) { return now - it.value().at > QuietMs; }))
        sum(now);
    if (m_glides && m_drawn > m_peak && now > m_last) {
        m_drawn = std::max(m_peak, m_drawn - SmoothPerSec * (now - m_last) / 1000.0);
        emit levelChanged();
    }
    const qint64 from = std::max(m_fell, m_held);
    m_fell = std::max(m_fell, now);
    m_last = std::max(m_last, now);
    if (now <= from || m_top <= Low)
        return;
    // it falls under the peak now no further than the peak
    m_top = std::max({Low, m_peak, m_top - FallPerSec * (now - from) / 1000.0});
    if (m_top <= Low || m_top <= m_peak)
        m_held = now; // it follows the peak, and holds again from the next higher one
    if (m_top <= Low && std::isnan(m_lufs))
        m_timer.stop();
    emit levelChanged();
}

static QColor zoneColor(double db, bool light) {
    return db > LevelMeter::Red ? QColor(light ? "#ad1c17" : "#e0605a") : db > LevelMeter::Yellow ? QColor(light ? "#a07800" : "#f0c94a") : QColor(light ? "#3d8b37" : "#4ad07a");
}

void LevelMeter::paintBar(QPainter *p) {
    const auto y = [this](double db) { return height() * (1 - (std::clamp(db, Low, 0.0) - Low) / -Low); };
    const double edges[] = {Low, Yellow, Red, 0};
    for (int i = 0; i < 3; ++i) {
        QColor c = zoneColor(edges[i] + 1, m_light);
        const auto fill = [&](double to) { p->fillRect(QRectF(0, y(to), width(), y(edges[i]) - y(to) - (i ? 1 : 0)), c); };
        if (drawn() > edges[i])
            fill(std::min(edges[i + 1], drawn()));
        c.setAlphaF(.16);
        fill(edges[i + 1]);
    }
    if (m_top > Low)
        p->fillRect(QRectF(0, std::min(y(m_top), height() - 3), width(), 3), zoneColor(m_top, m_light));
}

void LevelMeter::paint(QPainter *p) {
    if (m_bar)
        return paintBar(p);
    const double side = std::min(width(), height());
    const double w = side * .07, r = side / 2 - w / 2 - side * .05;
    const QPointF c(width() / 2, height() / 2);
    const QRectF box(c.x() - r, c.y() - r, 2 * r, 2 * r);
    // 270°, the gap at the bottom: from 225° (Qt counts anticlockwise from 3 o'clock) clockwise
    const auto deg = [](double db) { return 225.0 - 270.0 * (std::clamp(db, Low, 0.0) - Low) / -Low; };
    const QColor green(m_light ? "#3d8b37" : "#4ad07a"), yellow(m_light ? "#a07800" : "#f0c94a"), red(m_light ? "#ad1c17" : "#e0605a");
    const QColor ink(m_light ? "#073642" : "#eef3f4"), mute(m_light ? "#475c63" : "#9ab0b5");
    const struct { double from, to; QColor col; } zones[] = {{Low, Yellow, green}, {Yellow, Red, yellow}, {Red, 0, red}};
    p->setRenderHint(QPainter::Antialiasing);
    auto arc = [&](double from, double to, QColor col) {
        QPen pen(col, w, Qt::SolidLine, Qt::FlatCap);
        p->setPen(pen);
        p->drawArc(box, int(deg(from) * 16), int((deg(to) - deg(from)) * 16));
    };
    for (const auto &z : zones) {
        QColor faint = z.col;
        faint.setAlphaF(.16);
        arc(z.from, z.to, faint);
    }
    for (const auto &z : zones)
        if (m_peak > z.from)
            arc(z.from, std::min(z.to, m_peak), z.col);
    // the ticks at −18 and −6
    QColor tick = mute;
    tick.setAlphaF(.6);
    p->setPen(QPen(tick, std::max(1.0, side / 100)));
    for (double db : {Yellow, Red}) {
        const double a = qDegreesToRadians(deg(db));
        const QPointF d(std::cos(a), -std::sin(a));
        p->drawLine(c + d * (r + w / 2 + side * .01), c + d * (r + w / 2 + side * .035));
    }
    // the highest recent peak
    if (m_top > Low) {
        const double a = qDegreesToRadians(deg(m_top));
        const QPointF d(std::cos(a), -std::sin(a));
        const QColor col = m_top > Red ? red : m_top > Yellow ? yellow : green;
        p->setPen(QPen(col, std::max(2.0, side * .022), Qt::SolidLine, Qt::RoundCap));
        p->drawLine(c + d * (r - w / 2 - side * .025), c + d * (r + w / 2 + side * .025));
    }
    // the number, LUFS, and the level set in Setup
    const bool on = !std::isnan(m_lufs);
    QFont f("Barlow");
    f.setWeight(QFont::Bold);
    f.setPixelSize(int(side * .21));
    p->setFont(f);
    p->setPen(on ? ink : mute);
    p->drawText(QRectF(0, c.y() - side * .2, width(), side * .26), Qt::AlignHCenter | Qt::AlignBottom, text());
    f.setWeight(QFont::DemiBold);
    f.setPixelSize(int(side * .095));
    f.setLetterSpacing(QFont::AbsoluteSpacing, side * .008);
    p->setFont(f);
    p->setPen(mute);
    p->drawText(QRectF(0, c.y() + side * .07, width(), side * .12), Qt::AlignHCenter | Qt::AlignTop, "LUFS");
    if (m_target && on) {
        f.setWeight(QFont::Normal);
        f.setLetterSpacing(QFont::AbsoluteSpacing, 0);
        f.setPixelSize(int(side * .085));
        p->setFont(f);
        p->drawText(QRectF(0, c.y() + r * .78, width(), side * .12), Qt::AlignHCenter | Qt::AlignTop,
                    tr("aim %1").arg(QString::number(m_target).replace('-', QChar(0x2212))));
    }
}
