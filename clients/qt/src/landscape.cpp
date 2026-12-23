#include "landscape.h"

#include "ovcpclient.h"

#include <QImage>
#include <QPainter>
#include <QQuickWindow>

#include <algorithm>
#include <cmath>

SoundLandscape::SoundLandscape(QQuickItem *parent) : QQuickPaintedItem(parent) {
    m_rows.fill(QList<int>(Bands, 0), Rows);
    m_timer.setInterval(Every);
    connect(this, &SoundLandscape::lightChanged, this, [this] { update(); });
    m_timer.setTimerType(Qt::PreciseTimer);
    connect(&m_timer, &QTimer::timeout, this, [this] {
        if (!step()) {
            m_timer.stop();
            emit movingChanged();
        }
        update();
    });
}

QObject *SoundLandscape::source() const { return m_client; }

void SoundLandscape::setSource(QObject *client) {
    if (client == m_client)
        return;
    if (m_client)
        m_client->disconnect(this);
    m_client = qobject_cast<OvcpClient *>(client);
    if (m_client) {
        connect(m_client, &OvcpClient::spectrum, this, &SoundLandscape::hear);
        m_client->listen();
    }
    emit sourceChanged();
}

void SoundLandscape::hear(int channel, const QList<int> &bands) {
    if (bands.size() != Bands)
        return;
    m_heard[channel] = {bands, 0};
    if (!m_timer.isActive()) {
        m_timer.start();
        emit movingChanged();
    }
}

bool SoundLandscape::step() {
    QList<int> row(Bands, 0);
    for (Heard &h : m_heard)
        // a level that is not renewed is over (the server or the network is gone)
        if (h.age++ < 5)
            for (int b = 0; b < Bands; ++b)
                row[b] = std::max(row[b], std::clamp(h.bands[b], 0, 99));
    m_rows.removeLast();
    m_rows.prepend(row);
    return std::any_of(m_rows.begin(), m_rows.end(), [](const QList<int> &r) { return std::any_of(r.begin(), r.end(), [](int v) { return v > 0; }); });
}

// Column by column, the front line first: `top` is how high the lines so far reach in a column, and a line farther away
// shows only above it. A path with a gradient pen per line took 40 ms a picture; this takes about one.
QImage SoundLandscape::picture(int W, int H, double scale) const {
    QImage img(W, H, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    const double base = H - 8 * scale, back = H * .2, far = 1 / 1.95; // far: how large the farthest line is
    struct Rgb {
        double r, g, b;
    };
    // by level: green, yellow, red
    static const auto tints = [](Rgb green, Rgb yellow, Rgb red) {
        const std::pair<double, Rgb> stops[] = {{0, green}, {.26, green}, {.42, yellow}, {.54, yellow}, {.70, red}, {1.01, red}};
        QList<Rgb> t;
        for (int i = 0; i <= 100; ++i) {
            const double v = i / 100.0;
            int k = 0;
            while (v >= stops[k + 1].first)
                ++k;
            const double f = (v - stops[k].first) / (stops[k + 1].first - stops[k].first);
            const Rgb &a = stops[k].second, &b = stops[k + 1].second;
            t << Rgb{a.r + (b.r - a.r) * f, a.g + (b.g - a.g) * f, a.b + (b.b - a.b) * f};
        }
        return t;
    };
    static const QList<Rgb> onDark = tints({74, 208, 122}, {240, 201, 74}, {255, 84, 72}), onLight = tints({16, 112, 62}, {176, 104, 0}, {196, 24, 20});
    const QList<Rgb> &tint = m_light ? onLight : onDark;
    // a colour under what is there already
    const auto under = [&](int x, int y, const Rgb &c, double alpha) {
        if (y < 0 || y >= H || alpha <= 0)
            return;
        QRgb &d = reinterpret_cast<QRgb *>(img.scanLine(y))[x];
        const double a = alpha * (255 - qAlpha(d)) / 255;
        d = qRgba(std::min(255, qRed(d) + int(c.r * a)), std::min(255, qGreen(d) + int(c.g * a)), std::min(255, qBlue(d) + int(c.b * a)), std::min(255, qAlpha(d) + int(255 * a)));
    };
    QList<double> top(W, H);
    for (int r = 0; r < Rows; ++r) {
        const double z = double(r) / Rows, s = 1 / (1 + z * .95);
        const double w = W * .97 * s, x0 = W / 2.0 - w / 2, y0 = back + (base - back) * ((s - far) / (1 - far)), amp = H * .56 * s;
        const double alpha = !r ? 1 : m_light ? .28 + .67 * (1 - z) : .10 + .8 * std::pow(1 - z, 1.5), half = (r ? 1.1 * s + .2 : 2.4) * scale / 2;
        double high[Bands + 2] = {};
        for (int i = 0; i < Bands; ++i) // the ends go down to the ground
            high[i + 1] = std::pow(m_rows[r][i] / 99.0, 1.9) * std::sin(M_PI / 2 * std::min(1.0, i / 3.0)) * std::sin(M_PI / 2 * std::min(1.0, (Bands - 1 - i) / 4.0));
        double was = 0;
        for (int x = std::max(0, int(x0)); x < std::min(W, int(x0 + w)); ++x) {
            // a smooth line along the bands
            const double at = std::max(0.0, (x - x0) / w * (Bands - 1)), f = at + .5 - std::floor(at + .5);
            const int i = std::min(Bands, int(std::floor(at + .5)) + 1);
            const double v = .5 * (1 - f) * (1 - f) * high[i - 1] + (.5 + f * (1 - f)) * high[i] + .5 * f * f * high[std::min(Bands + 1, i + 1)];
            const double y = y0 - amp * v, last = x == std::max(0, int(x0)) ? y : was;
            was = y;
            const double a = std::min(y, last) - half, b = std::min(std::max(y, last) + half, top[x]);
            for (int py = int(std::floor(a)); py < b; ++py) {
                const double cover = std::min(b, py + 1.0) - std::max(a, double(py));
                under(x, py, tint[std::clamp(int((y0 - py) / amp * 100), 0, 100)], alpha * cover);
            }
            if (!r) // the front line glows
                for (int k = 1; k <= int(6 * scale); ++k)
                    for (const double gy : {a - k, std::max(y, last) + half + k})
                        under(x, int(gy), tint[std::clamp(int((y0 - y) / amp * 100), 0, 100)], .22 * (1 - k / (6 * scale + 1)));
            top[x] = std::min(top[x], a);
        }
    }
    return img;
}

void SoundLandscape::paint(QPainter *p) {
    const double scale = window() ? window()->effectiveDevicePixelRatio() : 1;
    QImage img = picture(int(width() * scale), int(height() * scale), scale);
    p->drawImage(QRectF(0, 0, width(), height()), img);
}
