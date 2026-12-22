#pragma once
// The Stream Deck XL, driven by the desktop app itself (#81; SD-11 to SD-15): on when Settings › Stream Deck is on.
// Its keys are worked out from the In-game screen's view of the server (RcpGame: the lanes, the duck, the match,
// the session, where each song is), so the deck shows what the app shows; its presses go out on the app's one RCP
// connection (RcpClient), REQ-tagged as every command. No connection, no presses: every key gray.
// The skin and brightness are the app's settings (Settings::deckSkin, deckBrightness).

#include "deckkeys.h"

#include <QElapsedTimer>
#include <QJsonArray>
#include <QObject>
#include <QPointer>
#include <QTimer>
#include <functional>

#include "deckdevice.h"
class RcpClient;
class RcpGame;
class Settings;

class StreamDeck : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool enabled READ enabled NOTIFY changed)
    Q_PROPERTY(bool rcpConnected READ rcpConnected NOTIFY changed)
    Q_PROPERTY(bool deckConnected READ deckConnected NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
    /// The model plugged in ("xl", "mk2", "neo", "mini", "pedal"), "" while none is.
    Q_PROPERTY(QString model READ model NOTIFY changed)
    /// The decks known, for the editor: [{id, name, short, cols, rows, screens}].
    Q_PROPERTY(QVariantList models READ models CONSTANT)
    /// What a key can do: [{fn, name}].
    Q_PROPERTY(QVariantList functions READ functions CONSTANT)

public:
    /// How long the score keys and New game must be held (SD-06, SD-15).
    static constexpr int HoldMs = 2000;
    /// How often the keys are worked out again (the time left moves, a hold comes due).
    static constexpr int TickMs = 100;
    using Factory = std::function<DeckDevice *()>;

    StreamDeck(RcpClient *rcp, RcpGame *game, Settings *settings, QObject *parent = nullptr);
    ~StreamDeck() override;

    /// Makes the device when the deck goes on: by default the Stream Deck on USB, or a fake one with
    /// PUCKSPIN_DECK_DEVICE=fake (the Robot tests).
    void setFactory(Factory f) { m_factory = std::move(f); }
    static DeckDevice *defaultDevice();

    bool enabled() const { return m_device; }
    /// On: look for the deck and drive it; off: blank its keys and let it go (another program may use it then).
    void setEnabled(bool on);
    bool rcpConnected() const;
    bool deckConnected() const;
    QString error() const;
    QString model() const;
    QVariantList models() const;
    QVariantList functions() const;
    DeckDevice *device() const { return m_device; }

    // ---- the deck editor (#88) ----
    /// A model's layout: a function per key, row by row (its standard one until it is changed).
    Q_INVOKABLE QStringList layout(const QString &model) const;
    /// What key `key` of the model does.
    Q_INVOKABLE void setKey(const QString &model, int key, const QString &fn);
    /// Two keys trade places (a key dragged onto another).
    Q_INVOKABLE void swapKeys(const QString &model, int a, int b);
    /// Back to the model's standard layout.
    Q_INVOKABLE void resetLayout(const QString &model);

    /// The keys as they are shown now.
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

private:
    Deck::State state() const;
    Deck::View view(const Deck::State &st) const;
    void tick();
    void send(const QStringList &commands);
    /// Announce set to `hold` (SD-20): down lowers the music; up, or the deck gone, brings it back.
    void announceDown();
    void announceUp();
    /// Sends the music back up, when that is still to do and the server is there.
    void bringBack();

    RcpClient *m_rcp;
    RcpGame *m_game;
    Settings *m_settings;
    Factory m_factory;
    QPointer<DeckDevice> m_device;
    QTimer m_ticker;
    QList<Deck::Face> m_shown;
    QString m_shownSkin;
    /// A key held for its 2 s (the score, New game), and since when.
    int m_held = -1;
    QElapsedTimer m_heldSince;
    QString m_lastError;
    /// The Announce key is down and holds the music low.
    bool m_announcing = false;
    /// The music is to come back up: until the server has answered, so a lost connection does not leave it low.
    bool m_bringBack = false;
    /// MIXER commands of it not answered yet on this connection, and which release they belong to.
    int m_unanswered = 0;
    int m_release = 0;
};
