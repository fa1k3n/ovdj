#pragma once
// The display stays on and this computer awake while music plays or a game is on (#767): the next goal must not wait for a password.
// The system is asked once when the app starts, so that a refusal is told before the game (GameCheck) and not found out in it.

#include <QElapsedTimer>
#include <QObject>
#include <QTimer>

#include <functional>
#include <memory>

class OvcpClient;

/// How the system is asked. It answers when it can, always on the event loop; what it holds goes when the program ends.
class AwakeLock : public QObject {
    Q_OBJECT
public:
    using QObject::QObject;
    virtual void take() = 0;
    virtual void letGo() = 0;
    /// This system's; with OVDJ_AWAKE set to `fake` or `refused` one that asks nobody (the tests).
    static std::unique_ptr<AwakeLock> ofTheSystem();

signals:
    void answered(bool held);
};

class KeepAwake : public QObject {
    Q_OBJECT
public:
    /// How often it is looked at, and how long after the last song or move of the clock it is let go: no intermission is longer.
    static constexpr int LookMs = 5000, AfterMs = 30 * 60000;

    KeepAwake(OvcpClient *client, std::unique_ptr<AwakeLock> lock, QObject *parent = nullptr, int look = LookMs, int after = AfterMs);
    /// Whether a song is heard, in the arena or from this computer's own songs.
    void setSounds(std::function<bool()> sounds) { m_sounds = std::move(sounds); }
    /// Asks the system for the first time, and looks from now on.
    void begin();
    /// The system said no when it was asked last.
    bool refused() const { return m_refused; }
    bool holds() const { return m_holds; }

signals:
    void changed();

private:
    void look();
    bool needed();
    void ask(bool on);

    OvcpClient *m_client;
    std::unique_ptr<AwakeLock> m_lock;
    std::function<bool()> m_sounds;
    QTimer m_look;
    QElapsedTimer m_last; // since it was needed
    QString m_clock;      // the game's, as it was last
    int m_after;
    bool m_holds = false, m_refused = false, m_seen = false;
};
