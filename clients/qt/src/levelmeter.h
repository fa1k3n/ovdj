#pragma once
// How loud the arena is, round, beside the landscape in In-game (#109; design/ux/109-meter-*.png): the short-term loudness
// in the middle, a decimal LUFS; a ring round it for the peaks, green, yellow from −18 dBFS and red from −6; a line on
// the ring at the highest recent peak, held 1.5 s, then falling 8 dB a second. From the server's SPECTRUM (RP-107), for
// one channel. Spotify's sound is never measured: the server sends nothing for it, and In-game hides the meter.

#include <QHash>
#include <QPointer>
#include <QQuickPaintedItem>
#include <QTimer>

class OvcpClient;

class LevelMeter : public QQuickPaintedItem {
    Q_OBJECT
    Q_PROPERTY(QObject *source READ source WRITE setSource NOTIFY sourceChanged)
    /// The channel it shows (the music's).
    Q_PROPERTY(int channel MEMBER m_channel NOTIFY channelChanged)
    /// More than one, as the mixer's master has (#322): their sound together. Empty: `channel` alone.
    Q_PROPERTY(QList<int> channels READ channels WRITE setChannels NOTIFY channelChanged)
    /// Upright, as on a mixing desk, without the number.
    Q_PROPERTY(bool bar MEMBER m_bar NOTIFY lightChanged)
    /// It glides from level to level (#406): up at once, down softly.
    Q_PROPERTY(bool glides MEMBER m_glides NOTIFY lightChanged)
    Q_PROPERTY(bool light MEMBER m_light NOTIFY lightChanged)
    /// The level set in Setup, LUFS; 0: none. Said under the number.
    Q_PROPERTY(int target MEMBER m_target NOTIFY targetChanged)
    /// The number as shown: "−13.8", or "–" when nothing is measured.
    Q_PROPERTY(QString text READ text NOTIFY levelChanged)
    Q_PROPERTY(double peak READ peak NOTIFY levelChanged)
    Q_PROPERTY(double top READ top NOTIFY levelChanged)

public:
    /// The ring's range, dBFS, and where its colours change.
    static constexpr double Low = -48, Yellow = -18, Red = -6;
    /// A level not renewed for `QuietMs` is over (they come 25 a second): the server is gone, or sends no more (#443).
    static constexpr int HoldMs = 1500, Every = 40, QuietMs = 300;
    static constexpr double FallPerSec = 8, SmoothPerSec = 60;

    explicit LevelMeter(QQuickItem *parent = nullptr);
    QObject *source() const;
    void setSource(QObject *client);
    QString text() const;
    QList<int> channels() const { return m_channels; }
    void setChannels(const QList<int> &channels);
    /// dBFS; at or under Low: nothing.
    double peak() const { return m_peak; }
    /// The highest recent peak, dBFS; at or under Low: none.
    double top() const { return m_top; }
    /// The level as it is drawn, dBFS: the peak, or on its way down to it.
    double drawn() const { return m_glides ? std::max(m_peak, m_drawn) : m_peak; }
    void paint(QPainter *p) override;

    /// A channel's level came at `now` ms: LUFS and dBFS, NaN for none.
    void hear(int channel, double lufs, double peak, qint64 now);
    /// Time goes on: the highest peak falls once held long enough.
    void tick(qint64 now);
    /// Nothing is heard, from now: the server is gone, or another one is there.
    void reset();

signals:
    void sourceChanged();
    void channelChanged();
    void lightChanged();
    void targetChanged();
    void levelChanged();

private:
    QPointer<OvcpClient> m_client;
    void paintBar(QPainter *p);
    int m_channel = 1;
    QList<int> m_channels;
    struct Level {
        double lufs, peak; // LUFS and dBFS
        qint64 at;         // when it came, ms
    };
    QHash<int, Level> m_each; // of each channel it shows
    void sum(qint64 now);
    bool m_bar = false;
    bool m_light = false;
    bool m_glides = false;
    double m_drawn = Low;
    int m_target = 0;
    double m_lufs = qQNaN();
    double m_peak = Low;
    double m_top = Low;
    qint64 m_held = 0;  // the top is held until then
    qint64 m_fell = 0;  // the top has fallen until then
    qint64 m_last = 0;  // the bar has glided until then
    QTimer m_timer;
};
