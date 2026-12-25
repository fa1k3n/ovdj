#pragma once
// A Contour ShuttlePRO v2 as a control surface (#384). The jog steps through a song and the shuttle winds it, both heard in the
// headphones, never in the arena; the page that shows the song (Media, the Set list's timeline) says which one and moves its
// line. The buttons do what they were taught in Setup, on the app's one OVCP connection.

#include <QElapsedTimer>
#include <QJsonObject>
#include <QObject>
#include <QPointer>
#include <QTimer>
#include <QVariantList>
#include <functional>
#include <optional>

#include "announcer.h"
#include "shuttledevice.h"
class OvcpGame;
class Settings;

class Shuttle : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool enabled READ enabled NOTIFY changed)
    Q_PROPERTY(bool plugged READ plugged NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
    /// The functions: [{fn, group, name, button (0 for none)}].
    Q_PROPERTY(QVariantList rows READ rows NOTIFY changed)
    /// The lanes' names, to add a shortcut.
    Q_PROPERTY(QStringList lanes READ lanes NOTIFY changed)
    /// The function that waits for its button, "" for none.
    Q_PROPERTY(QString learning READ learning NOTIFY changed)
    /// Where the ring is, -7 to 7: 0 in the middle.
    Q_PROPERTY(int position READ position NOTIFY positionChanged)
    /// What was moved or pressed last, in words, to see in Setup that it works.
    Q_PROPERTY(QString last READ last NOTIFY lastChanged)

public:
    using Factory = std::function<ShuttleDevice *()>;
    /// The jog's steps are told together, at most this often; the ring moves the song this often.
    static constexpr int JogMs = 80, RollMs = 100;
    /// How much of the song is heard at each move: a little longer than to the next one, so that there is no gap.
    static constexpr int PieceMs = 140;
    /// The jog rests when it has not moved for this long.
    static constexpr int RestMs = 250;

    Shuttle(OvcpGame *game, Settings *settings, QObject *parent = nullptr);
    ~Shuttle() override;
    void setFactory(Factory f) { m_factory = std::move(f); }
    void setEnabled(bool on);

    bool enabled() const { return m_device; }
    bool plugged() const { return m_device && m_device->connected(); }
    QString error() const { return m_device ? m_device->problem() : QString(); }
    QVariantList rows() const;
    QStringList lanes() const;
    QString learning() const { return m_learning; }
    int position() const { return m_position; }
    QString last() const { return m_last; }
    ShuttleDevice *device() const { return m_device; }

    /// The next button pressed does `fn`; "" stops waiting.
    Q_INVOKABLE void learn(const QString &fn);
    /// `fn` has no button any more; a shortcut leaves the list.
    Q_INVOKABLE void clear(const QString &fn);
    /// The buttons as they were from the start.
    Q_INVOKABLE void reset();
    /// The page moved its line to `sec` in the song: that place is heard in the headphones, at the level of `lane` if given.
    Q_INVOKABLE void hear(const QString &clip, double sec, const QString &lane = {});

    /// How fast the song goes at a place of the ring, 1 as it is played.
    static double speed(int position);
    /// The buttons before anyone set them.
    static QJsonObject defaults();
    /// Without what is not understood; a button does one thing.
    static QJsonObject cleaned(const QJsonObject &from);

signals:
    void changed();
    void positionChanged();
    void lastChanged();
    /// A short message for the operator.
    void toast(const QString &text);
    /// The jog went so many steps, clockwise above 0.
    void jogged(int steps);
    /// … and has come to rest.
    void rested();
    /// The ring is turned: the song goes on by so many seconds, back below 0.
    void rolled(double sec);
    /// A button for the page: "play", "in", "out", "next", "prev".
    void pressed(const QString &fn);

private:
    void take(const QByteArray &report);
    void press(int button, bool down);
    void turn(int position);
    void tellJog();
    void letGo();
    void silence();
    void keep(const QJsonObject &buttons);
    void say(const QString &text);
    QString functionOf(int button) const;
    QString laneNamed(const QString &name) const;

    struct Piece {
        QString clip, lane;
        qint64 ms = 0;
    };

    OvcpGame *m_game;
    Settings *m_settings;
    Factory m_factory;
    QPointer<ShuttleDevice> m_device;
    ShuttleState m_state;
    QJsonObject m_buttons; // {function: button}
    QString m_learning, m_last;
    int m_position = 0, m_steps = 0;
    QTimer m_jog, m_rest, m_roll;
    QElapsedTimer m_since;
    /// One is asked for at a time; the newest waits for the answer.
    bool m_asking = false;
    std::optional<Piece> m_next;
    /// The song that plays on by itself, at the speed it is played.
    QString m_flows;
    /// It was said that nobody hears it, or why not.
    bool m_told = false;
    Announcer m_announce;
};
