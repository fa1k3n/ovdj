#pragma once
// A Stream Deck, driven by the desktop app itself (#81; SD-11 to SD-14, SD-24, SD-25): one for each that was added in Setup ›
// Controllers (#435), on when it is switched on there.
// Its keys are worked out from the In-game screen's view of the server (OvcpGame: the lanes, the duck, the match,
// the session, where each song is), so the deck shows what the app shows; its presses go out on the app's one OVCP
// connection (OvcpLink), REQ-tagged as every command. No connection, no presses: every key gray.
// Its keys, its skin and its brightness are its own (Control).

#include "deckkeys.h"

#include <QElapsedTimer>
#include <QHash>
#include <QJsonArray>
#include <QObject>
#include <QPointer>
#include <QSize>
#include <QTimer>
#include <functional>

#include "deckdevice.h"
class OvcpLink;
class OvcpGame;
class Pulse;
class Control;

class StreamDeck : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool enabled READ enabled NOTIFY changed)
    Q_PROPERTY(bool ovcpConnected READ ovcpConnected NOTIFY changed)
    Q_PROPERTY(bool deckConnected READ deckConnected NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
    /// The model plugged in ("xl", "mk2", "neo", "mini", "pedal"), "" while none is.
    Q_PROPERTY(QString model READ model NOTIFY changed)
    /// The deck plugged in: {name, cols, rows}; empty while none is.
    Q_PROPERTY(QVariantMap plugged READ plugged NOTIFY gridChanged)
    /// The editor's grid (#139): columns and rows, whether they were chosen (else they are the plugged deck's, or 8 × 4),
    /// and its keys, row by row: [{fn, name, icon, commands}].
    Q_PROPERTY(int cols READ cols NOTIFY gridChanged)
    Q_PROPERTY(int rows READ rows NOTIFY gridChanged)
    Q_PROPERTY(bool sized READ sized NOTIFY gridChanged)
    Q_PROPERTY(QVariantList keys READ keys NOTIFY gridChanged)
    /// Its rows as a place for the level meter (#406): [{row (from 1), free: no key there shows anything}]; none on a deck without pictures.
    Q_PROPERTY(QVariantList meterRows READ meterRows NOTIFY meterRowsChanged)
    /// What a key can do: [{fn, name}].
    Q_PROPERTY(QVariantList functions READ functions CONSTANT)

public:
    /// How long a key shows that the server said no to its commands (SD-25).
    static constexpr int ErrorMs = 3000;
    /// How often the keys are worked out again (the time left moves).
    static constexpr int TickMs = 100;
    /// How often the greeting (SD-32) shows its next picture.
    static constexpr int GreetMs = 40;
    /// A deck back within this was only away for a moment, a loose cable: no greeting. The deck is looked for every 2 s.
    static constexpr int AwayMs = 5000;
    /// The meter (#406): the highest recent peak is held for so long; nothing heard for so long is silence.
    static constexpr int PeakHoldMs = 1500, QuietMs = 500;
    /// How fast the meter falls, dB a second.
    static constexpr double MeterFall = 40;
    using Factory = std::function<DeckDevice *()>;

    StreamDeck(OvcpLink *link, OvcpGame *game, Control *settings, QObject *parent = nullptr);
    ~StreamDeck() override;

    /// Makes the device when the deck goes on: by default the one with its serial number (DeckDevice::make).
    void setFactory(Factory f) { m_factory = std::move(f); }
    /// What the alert key shows ({text, time}, empty: nothing), and what a press of it does (#414).
    void setAlert(std::function<QVariantMap()> now, std::function<void()> close) { m_alert = std::move(now), m_closeAlert = std::move(close); }

    bool enabled() const { return m_device; }
    /// On: look for the deck and drive it; off: blank its keys and let it go (another program may use it then).
    void setEnabled(bool on);
    bool ovcpConnected() const;
    bool deckConnected() const;
    QString error() const;
    QString model() const;
    QVariantMap plugged() const;
    int cols() const { return size().width(); }
    int rows() const { return size().height(); }
    bool sized() const;
    QVariantList keys() const;
    QVariantList functions() const;
    QVariantList meterRows() const;
    /// What moves with the music (#406).
    void setPulse(Pulse *pulse);
    /// A channel's peak came, dBFS; NaN for none.
    void hear(int channel, double peak);
    /// The lane a shortcut key has now ("1-60"), or "".
    Q_INVOKABLE QString laneOn(int key) const;
    DeckDevice *device() const { return m_device; }

    // ---- the deck editor (#88) ----
    /// What the grid's keys do now, row by row.
    Deck::Bindings grid() const;
    /// So many columns and rows (1 × 1 to 8 × 4); 0 × 0: as the deck plugged in. The keys left out are kept.
    Q_INVOKABLE void setSize(int cols, int rows);
    /// What key `key` of the grid does; a key made "commands" keeps what it had of its own.
    Q_INVOKABLE void setKey(int key, const QString &fn);
    /// The name, the icon and the OVCP lines of a "commands" key.
    Q_INVOKABLE void setCommands(int key, const QString &name, const QString &icon, const QString &commands);
    /// Two keys trade places (a key dragged onto another).
    Q_INVOKABLE void swapKeys(int a, int b);
    /// Back to the standard layout.
    Q_INVOKABLE void resetLayout();

    /// The greeting is on the keys (SD-32), and how many there have been.
    bool greeting() const { return m_greetTimer.isActive(); }
    int greeted() const { return m_greeted; }
    /// How long a deck is away before it is greeted again (the tests').
    void setAway(int ms) { m_awayMs = ms; }

    /// The keys as they are shown now, or will be after the greeting.
    QList<Deck::Face> faces() const { return m_shown; }
    QJsonArray facesJson() const;
    /// A key goes down or up (from the deck, or the automation port).
    void key(int key, bool down);
    /// Works the keys out again and shows those that changed.
    void draw();
    /// Blanks the keys and lets the deck go (at quit).
    void stop();

signals:
    void changed();
    void gridChanged();
    void meterRowsChanged();

private:
    /// Listens to the level while a row shows it.
    void followLevel();
    /// The meter falls on from what was heard last.
    void settle();
    QSize size() const;
    /// The key of the grid that is on key `key` of the deck, -1 for none: the deck shows the grid's upper left part.
    int onGrid(int key) const;
    /// Changes one or more keys of the grid and keeps them all.
    void keep(const Deck::Bindings &grid);
    Deck::State state() const;
    Deck::State positions(Deck::State st) const;
    /// The shortcut Someone else (#453), and whether its keys are shown: everyone on the card.
    bool isSomeone(const QString &id) const;
    bool choosing() const;
    bool m_someone = false;
    /// The key of a player to choose while it is asked who scored (#688): "who-17".
    static inline const QString Who = "who-";
    Deck::View view(const Deck::State &st) const;
    void tick();
    /// The deck that comes now is greeted: the setting is on, and it was not here a moment ago.
    bool greets() const;
    /// Starts the greeting if the deck that came gets one; shows its next picture; ends it, with the shortcuts on every key.
    void greet();
    void greetOn();
    void greetEnd();
    /// Sends in order; with `key`, a key of the grid, an error is shown on it for a moment.
    void send(const QStringList &commands, int key = -1, bool pad = false);
    /// Announce set to `hold` (SD-20): down lowers the music; up, or the deck gone, brings it back.
    void announceDown();
    void announceUp();
    void letGo(); // of everything that is held: its keys never say that they went up
    /// The Headphones key is down (#90), and a shortcut was pressed meanwhile.
    bool m_listening = false, m_listened = false;
    /// Sends the music back up, when that is still to do and the server is there.
    void bringBack();

    OvcpLink *m_link;
    OvcpGame *m_game;
    QPointer<Pulse> m_pulse;
    QList<int> m_free; // the rows with nothing on them
    double m_level = Deck::MeterLow, m_top = Deck::MeterLow, m_peak = Deck::MeterLow;
    QElapsedTimer m_heard, m_topAt, m_settled;
    Control *m_settings;
    Factory m_factory;
    QPointer<DeckDevice> m_device;
    QTimer m_ticker, m_greetTimer;
    /// Since the greeting began, and since the deck went away (not valid: it has not been here).
    QElapsedTimer m_greetSince, m_gone;
    /// The greeting's pictures as shown last.
    QList<QImage> m_greetShown;
    int m_greeted = 0, m_awayMs = AwayMs;
    /// No deck is here and the next one is greeted: its keys begin dark.
    std::function<QVariantMap()> m_alert;
    std::function<void()> m_closeAlert;
    QElapsedTimer m_flash; // what the alert key flashes by
    bool m_dark = false;
    QList<Deck::Face> m_shown;
    QString m_shownSkin;
    /// The keys of the grid whose commands the server said no to: what it said, and since when.
    struct Failed {
        QString said;
        QElapsedTimer since;
    };
    QHash<int, Failed> m_failed;
    /// How often each of them was pressed: what comes back from a press before the last is not shown.
    QHash<int, int> m_presses;
    QString m_lastError;
    QHash<int, QString> m_holds; // the shortcuts that announce, by the key that holds them
    /// The Announce key is down and holds the music low.
    bool m_announcing = false;
    /// … and what is said into the microphone goes to the arena.
    bool m_talks = false;
    /// The music is to come back up: until the server has answered, so a lost connection does not leave it low.
    bool m_bringBack = false;
    /// MIXER commands of it not answered yet on this connection, and which release they belong to.
    int m_unanswered = 0;
    int m_release = 0;
};
