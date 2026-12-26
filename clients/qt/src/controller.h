#pragma once
// A DJ controller over MIDI (#273): what each of its buttons, faders and knobs does, learned by pressing or moving it.
// As the Stream Deck, it works from the In-game view of the server (OvcpGame) and sends on the app's one OVCP connection.
// Its lights show what the server says, not what was pressed. A fader takes hold of a level only when it passes it.
// It may be a mixing surface as well (#326): the Mixer page's faders and mutes, and a motor fader or a ring of lights follows its level.
// The layout (two decks, each a lane by its name; a control for each function) is kept in the settings, and in a file to share.

#include <QHash>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QPointer>
#include <QSet>
#include <QTimer>
#include <QUrl>
#include <QVariantList>
#include <functional>

#include "announcer.h"
#include "mididevice.h"
class OvcpClient;
class OvcpGame;
class Control;

class Controller : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool enabled READ enabled NOTIFY changed)
    Q_PROPERTY(bool plugged READ plugged NOTIFY changed)
    Q_PROPERTY(QString device READ device NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
    /// The functions, group by group: [{fn, group, name, kind ("button", "level", "turn"), control (in words, "" for none), on, level, held, follows}].
    Q_PROPERTY(QVariantList rows READ rows NOTIFY changed)
    /// The lanes' names, for the decks and the shortcuts, and what decks A and B have.
    Q_PROPERTY(QStringList lanes READ lanes NOTIFY changed)
    Q_PROPERTY(QString deckA READ deckA NOTIFY changed)
    Q_PROPERTY(QString deckB READ deckB NOTIFY changed)
    /// The function that waits for its control, "" for none.
    Q_PROPERTY(QString learning READ learning NOTIFY changed)
    /// There is a ready layout for it, and nothing is set yet.
    Q_PROPERTY(bool ready READ ready NOTIFY changed)
    /// What it makes the controls do, in words.
    Q_PROPERTY(QString readyHint READ readyHint NOTIFY changed)

public:
    using Factory = std::function<MidiDevice *()>;
    /// How near the lane's level a fader takes hold without passing it.
    static constexpr double Near = 0.03;
    /// A level goes out at most this often, and the server glides to it over FadeMs.
    static constexpr int SendMs = 10, FadeMs = 20;
    /// A level that somebody else changed is let go of when the fader has rested this long.
    static constexpr int RestMs = 500;
    /// How long a motor fader may be on its way: what it says meanwhile is no hand.
    static constexpr int FollowMs = 500;
    /// How near its level a motor may stop.
    static constexpr double Stops = 0.02;

    Controller(OvcpClient *ovcp, OvcpGame *game, Control *settings, QObject *parent = nullptr);
    ~Controller() override;
    void setFactory(Factory f) { m_factory = std::move(f); }
    void setEnabled(bool on);

    bool enabled() const { return m_device; }
    bool plugged() const { return m_device && m_device->connected(); }
    QString device() const { return m_device ? m_device->name() : QString(); }
    QString error() const { return m_device ? m_device->problem() : QString(); }
    QVariantList rows() const;
    QStringList lanes() const;
    QString deckA() const { return deck("a"); }
    QString deckB() const { return deck("b"); }
    QString learning() const { return m_learning; }
    bool ready() const;
    QString readyHint() const;
    MidiDevice *midi() const { return m_device; }

    /// `which` ("a", "b") plays this lane; "" for none.
    Q_INVOKABLE void setDeck(const QString &which, const QString &lane);
    /// The next control pressed or moved does `fn`; "" stops waiting.
    Q_INVOKABLE void learn(const QString &fn);
    /// `fn` has no control any more; a shortcut leaves the list.
    Q_INVOKABLE void clear(const QString &fn);
    /// The fader or knob of `fn` can show its level (a motor, a ring of lights): it is told the level when that changes.
    Q_INVOKABLE void setFollows(const QString &fn, bool on);
    Q_INVOKABLE void useReady();
    Q_INVOKABLE void save(const QUrl &file);
    Q_INVOKABLE void load(const QUrl &file);

    /// A control's name in the layout: "note:0:11", "cc:0:19", "bend:0"; empty for what is no control.
    static QString controlOf(int status, int a);
    static QString words(const QString &control);
    /// A layout as read from a file or the settings; without what is not understood. Empty when it is no layout.
    static QJsonObject layoutOf(const QJsonObject &from);

signals:
    void changed();
    /// A short message for the operator.
    void toast(const QString &text);
    /// The browse knob was turned so many songs down the list (up when negative), and a deck's load button pressed: Media
    /// does both, as the song that is chosen is its own.
    void browsed(int songs);
    void loadPressed(const QString &lane);

private:
    /// Where a fader or knob is, and whether it has hold of its level.
    struct Fader {
        double at = -1, sent = -1, goal = -1; // goal: where a motor was told to go
        qint64 moved = 0, told = 0;
        bool held = false;
    };
    static bool isLevel(const QString &fn) { return !fn.startsWith("pad:") && (fn.endsWith(".level") || fn.endsWith(".fader") || fn == "ear.blend"); }
    /// The bus of "bus:2.fader" and "bus:2.mute"; 0 for the master, -1 for what is not the mixer's.
    static int busOf(const QString &fn);
    /// The mixer's strip of a bus, empty when there is none.
    QVariantMap strip(int ch) const;
    bool follows(const QString &fn) const { return m_layout["follows"].toArray().contains(fn); }
    void follow();
    /// A knob without ends: it says how far it was turned, not where it is.
    static bool isTurn(const QString &fn) { return fn == "browse"; }
    static int stepsOf(int b);
    QString deck(const QString &which) const { return m_layout["decks"].toObject()[which].toString(); }
    QString control(const QString &fn) const { return m_layout["controls"].toObject()[fn].toString(); }
    QString functionOf(const QString &control) const;
    /// The lane that `fn` acts on, "" for none.
    QString laneOf(const QString &fn) const;
    QString laneNamed(const QString &name) const;
    void keep(const QJsonObject &layout);
    void take(int status, int a, int b);
    void learned(const QString &fn, const QString &control);
    void press(const QString &fn, bool down);
    void move(const QString &fn, double x);
    void flush();
    /// The level `fn` has at the server, 0–1; -1 when there is none.
    double levelOf(const QString &fn) const;
    bool lit(const QString &fn) const;
    void lights();
    void again();

    OvcpClient *m_ovcp;
    OvcpGame *m_game;
    Control *m_settings;
    Factory m_factory;
    QPointer<MidiDevice> m_device;
    QJsonObject m_layout;
    QString m_learning;
    QHash<QString, Fader> m_faders;
    QSet<QString> m_down;
    /// Levels to send, by lane.
    QHash<QString, double> m_left;
    QTimer m_send, m_ticker;
    /// What each light was last told.
    QHash<QString, bool> m_lit;
    Announcer m_announce;
};
