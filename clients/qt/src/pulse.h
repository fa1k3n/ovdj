#pragma once
// What moves with the music (#406), on the screen and on the Stream Deck: the beat of the songs that play, from where the server
// measured it, and the one burst when a goal's song starts. Calm: never more than two and a half beats a second, a soft edge, and
// nothing at all when the system is set to reduce animation.

#include <QElapsedTimer>
#include <QHash>
#include <QList>
#include <QObject>
#include <QSet>
#include <QTimer>

class OvcpClient;
class OvcpGame;
class Settings;
class Util;

class Pulse : public QObject {
    Q_OBJECT
    /// Counts up while something moves: what reads at() and burst() reads this too, to be worked out again.
    Q_PROPERTY(int frame READ frame NOTIFY moved)
    /// Something moves now (for the tests).
    Q_PROPERTY(bool moving READ moving NOTIFY movingChanged)

public:
    /// Beats closer than Closest are shown every second time. A beat comes up in Rise and goes out in Fall, ms.
    static constexpr int Every = 40, Closest = 400, Rise = 60, Fall = 320;
    /// How long a burst is, ms.
    static constexpr int BurstMs = 450;

    Pulse(OvcpClient *client, OvcpGame *game, Settings *settings, Util *util, QObject *parent = nullptr);

    int frame() const { return m_frame; }
    bool moving() const { return m_timer.isActive(); }
    /// How much of the beat is seen on a lane now, 0 to 1.
    Q_INVOKABLE double at(const QString &addr) const;
    /// How far the burst of a lane has come, 0 to 1; -1 for none.
    Q_INVOKABLE double burst(const QString &addr) const;

    /// The beats that are shown of all: every second one of a fast song.
    static QList<int> shown(const QList<int> &beats);
    /// How much of a beat is seen at `ms` into the song.
    static double strength(const QList<int> &beats, qint64 ms);

signals:
    void moved();
    void movingChanged();

private:
    void look();
    void step();
    void ask(const QString &clip);
    bool isGoal(const QString &addr) const;

    OvcpClient *m_client;
    OvcpGame *m_game;
    Settings *m_settings;
    Util *m_util;
    QTimer m_timer;
    int m_frame = 0;
    QHash<QString, QList<int>> m_beats; // by clip; empty: none, or asked for
    QHash<QString, QString> m_playing;  // lane → clip
    QSet<QString> m_held;               // the lanes that had a song in play at the last look, also paused or covered
    bool m_known = false;               // there was a last look on this connection
    QHash<QString, QElapsedTimer> m_bursts;
};
