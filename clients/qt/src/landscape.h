#pragma once
// What the arena hears, as a landscape in In-game (DC-59): the newest sound is the line in front, and the lines before it
// move away and fade, green, yellow and red by level. Painted, so it shows with every scene graph.

#include <QHash>
#include <QImage>
#include <QList>
#include <QPointer>
#include <QQuickPaintedItem>
#include <QTimer>

class OvcpClient;

class SoundLandscape : public QQuickPaintedItem {
    Q_OBJECT
    Q_PROPERTY(QObject *source READ source WRITE setSource NOTIFY sourceChanged)
    /// On a light ground: darker lines, and those far away fade less.
    Q_PROPERTY(bool light MEMBER m_light NOTIFY lightChanged)
    /// Something sounds, or did a moment ago.
    Q_PROPERTY(bool moving READ moving NOTIFY movingChanged)

public:
    static constexpr int Rows = 44, Bands = 56, Every = 40;

    explicit SoundLandscape(QQuickItem *parent = nullptr);
    QObject *source() const;
    void setSource(QObject *client);
    bool moving() const { return m_timer.isActive(); }
    void paint(QPainter *p) override;
    /// The picture, `scale` pixels to a point.
    QImage picture(int width, int height, double scale = 1) const;

    /// A channel's levels came, 0 to 99.
    void hear(int channel, const QList<int> &bands);
    /// A step: the loudest of the channels becomes the line in front. False once all is flat.
    bool step();
    /// Newest first.
    const QList<QList<int>> &rows() const { return m_rows; }

signals:
    void sourceChanged();
    void lightChanged();
    void movingChanged();

private:
    struct Heard {
        QList<int> bands;
        int age = 0;
    };
    QPointer<OvcpClient> m_client;
    QHash<int, Heard> m_heard;
    QList<QList<int>> m_rows;
    QTimer m_timer;
    bool m_light = false;
};
