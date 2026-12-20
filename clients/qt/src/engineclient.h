#pragma once
// The connection to rinkdj-engine (docs/protocol.md): the game state it sends, and the commands to it.

#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QTimer>
#include <QUrl>
#include <QVariant>
#include <QWebSocket>

class EngineClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(QUrl url READ url WRITE setUrl NOTIFY urlChanged)
    Q_PROPERTY(bool connected READ connected NOTIFY connectedChanged)
    Q_PROPERTY(QString engineVersion READ engineVersion NOTIFY connectedChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY stateChanged)
    Q_PROPERTY(QVariantList slotList READ slotList NOTIFY stateChanged)
    Q_PROPERTY(QVariantList queue READ queue NOTIFY stateChanged)
    Q_PROPERTY(QVariant now READ now NOTIFY stateChanged)
    Q_PROPERTY(QVariant nowTrack READ nowTrack NOTIFY stateChanged)
    Q_PROPERTY(QVariant resumeTrack READ resumeTrack NOTIFY stateChanged)
    Q_PROPERTY(int homeScore READ homeScore NOTIFY stateChanged)
    Q_PROPERTY(int awayScore READ awayScore NOTIFY stateChanged)
    Q_PROPERTY(int period READ period NOTIFY stateChanged)
    Q_PROPERTY(bool clockRunning READ clockRunning NOTIFY stateChanged)
    Q_PROPERTY(bool autoAdvance READ autoAdvance NOTIFY stateChanged)
    Q_PROPERTY(QVariantMap teams READ teams NOTIFY stateChanged)
    Q_PROPERTY(QString session READ session NOTIFY stateChanged)
    Q_PROPERTY(bool dirty READ dirty NOTIFY stateChanged)
    Q_PROPERTY(QVariantList sessions READ sessions NOTIFY sessionsChanged)
    /// Spotify's status from the engine: state (off, out, login, connecting, ready, error), user, text, url, redirect, sim.
    Q_PROPERTY(QVariantMap spotify READ spotify NOTIFY spotifyChanged)
    /// The engine's sound output: output (ok, missing, lost, off) and error, the words for the operator.
    Q_PROPERTY(QVariantMap audio READ audio NOTIFY audioChanged)
    /// True when the engine has no sound output it should have: show it loudly.
    Q_PROPERTY(bool silent READ silent NOTIFY audioChanged)
    Q_PROPERTY(double pos READ pos NOTIFY ticked)
    Q_PROPERTY(double fadeLeft READ fadeLeft NOTIFY ticked)
    Q_PROPERTY(double clock READ clock NOTIFY ticked)
    // The Stream Deck (requirements/04-sd-stream-deck.md): its 32 keys as the engine draws them, and whether one is plugged in.
    Q_PROPERTY(QVariantList deckKeys READ deckKeys NOTIFY deckChanged)
    Q_PROPERTY(bool deckConnected READ deckConnected NOTIFY deckChanged)
    Q_PROPERTY(QString deckSkin READ deckSkin NOTIFY deckChanged)
    Q_PROPERTY(int deckBrightness READ deckBrightness NOTIFY deckChanged)

public:
    static constexpr int Protocol = 1;

    explicit EngineClient(QObject *parent = nullptr);

    QUrl url() const { return m_url; }
    void setUrl(const QUrl &url);
    bool connected() const { return m_connected; }
    QString engineVersion() const { return m_engineVersion; }
    bool ready() const { return !m_state.isEmpty(); }

    QVariantList slotList() const;
    QVariantList queue() const;
    QVariant now() const;
    QVariant nowTrack() const;
    QVariant resumeTrack() const;
    int homeScore() const;
    int awayScore() const;
    int period() const;
    bool clockRunning() const;
    bool autoAdvance() const;
    QVariantMap teams() const;
    QString session() const;
    bool dirty() const;
    QVariantList sessions() const { return m_sessions; }
    QVariantMap spotify() const { return m_spotify; }
    QVariantMap audio() const { return m_audio; }
    bool silent() const {
        const QString o = m_audio.value("output").toString();
        return m_connected && (o == "missing" || o == "lost");
    }
    double pos() const { return m_pos; }
    double fadeLeft() const { return m_fade; }
    double clock() const { return m_clock; }
    QVariantList deckKeys() const { return m_deck.value("keys").toArray().toVariantList(); }
    bool deckConnected() const { return m_deck.value("connected").toBool(); }
    QString deckSkin() const { return m_deck.value("skin").toString(); }
    int deckBrightness() const { return m_deck.value("brightness").toInt(); }
    QJsonObject stateJson() const { return m_state; }

    /// Start connecting, and keep reconnecting whenever the connection drops.
    Q_INVOKABLE void start();
    Q_INVOKABLE void stop();
    /// Send a command as given; returns false (and tells the user) when not connected.
    Q_INVOKABLE bool send(const QVariantMap &cmd);

    Q_INVOKABLE bool playSlot(const QString &slot) { return send({{"cmd", "play_slot"}, {"slot", slot}}); }
    Q_INVOKABLE bool next() { return send({{"cmd", "next"}}); }
    Q_INVOKABLE bool pause() { return send({{"cmd", "pause"}}); }
    Q_INVOKABLE bool fade() { return send({{"cmd", "fade"}}); }
    Q_INVOKABLE bool panic() { return send({{"cmd", "panic"}}); }
    Q_INVOKABLE bool score(const QString &team, int delta) { return send({{"cmd", "score"}, {"team", team}, {"delta", delta}}); }
    Q_INVOKABLE bool clockToggle() { return send({{"cmd", "clock_toggle"}}); }
    Q_INVOKABLE bool periodNext() { return send({{"cmd", "period_next"}}); }
    Q_INVOKABLE bool setAutoAdvance(bool on) { return send({{"cmd", "auto"}, {"on", on}}); }
    Q_INVOKABLE bool setNext(const QString &slot, int i) { return send({{"cmd", "set_next"}, {"slot", slot}, {"i", i}}); }
    Q_INVOKABLE bool queueRow(int i) { return send({{"cmd", "queue_row"}, {"i", i}}); }
    Q_INVOKABLE bool reshuffle() { return send({{"cmd", "reshuffle"}}); }
    Q_INVOKABLE bool newGame() { return send({{"cmd", "new_game"}}); }
    Q_INVOKABLE bool nudgeStart(const QString &slot, int i, double delta) { return send({{"cmd", "nudge_start"}, {"slot", slot}, {"i", i}, {"delta", delta}}); }
    Q_INVOKABLE bool setStart(const QString &slot, int i, double start) { return send({{"cmd", "set_start"}, {"slot", slot}, {"i", i}, {"start", start}}); }
    Q_INVOKABLE bool preview(const QString &slot, int i) { return send({{"cmd", "preview"}, {"slot", slot}, {"i", i}}); }
    Q_INVOKABLE bool setTeams(const QString &homeName, const QString &homeShort, const QString &awayName, const QString &awayShort);
    /// Save under `name`, or under the current session's name when it is empty.
    Q_INVOKABLE bool sessionSave(const QString &name, bool overwrite);
    Q_INVOKABLE bool sessionLoad(const QString &name, bool fresh) { return send({{"cmd", "session_load"}, {"name", name}, {"fresh", fresh}}); }
    Q_INVOKABLE bool sessionDelete(const QString &name) { return send({{"cmd", "session_delete"}, {"name", name}}); }
    /// A deck key goes down, or up (New game acts only when held for 2 s).
    Q_INVOKABLE bool deckPress(int key, bool down) { return send({{"cmd", "deck_press"}, {"key", key}, {"down", down}}); }
    Q_INVOKABLE bool setDeckBrightness(int value) { return send({{"cmd", "deck_brightness"}, {"value", value}}); }
    Q_INVOKABLE bool setDeckSkin(const QString &skin) { return send({{"cmd", "deck_skin"}, {"skin", skin}}); }

    Q_INVOKABLE bool spotifyLogin() { return send({{"cmd", "spotify_login"}}); }
    /// Finish the login with where the browser ended up.
    Q_INVOKABLE bool spotifyCode(const QString &url) { return send({{"cmd", "spotify_code"}, {"url", url.trimmed()}}); }
    Q_INVOKABLE bool spotifyLogout() { return send({{"cmd", "spotify_logout"}}); }
    /// Add a Spotify track, album or playlist to a slot, or to the queue when slot is empty.
    Q_INVOKABLE bool addLink(const QString &slot, const QString &link);

    /// The slot with this id, or an empty map.
    Q_INVOKABLE QVariantMap slotById(const QString &id) const;

    /// Handle one message from the engine (public for the tests).
    void handleMessage(const QString &text);

signals:
    void urlChanged();
    void connectedChanged();
    void stateChanged();
    void sessionsChanged();
    void spotifyChanged();
    void audioChanged();
    void deckChanged();
    void ticked();
    /// A message for the user from the engine, or about the connection.
    void toast(const QString &text);
    /// The engine refused a command. `code` is "exists" (with `name`) when Save as would replace another session.
    void engineError(const QString &text, const QString &code, const QString &name);

private:
    void open();
    void retryLater();
    QVariantMap trackAt(const QJsonObject &now) const;

    QWebSocket m_ws;
    QUrl m_url;
    QTimer m_retry;
    int m_backoff = 500;
    bool m_running = false;
    bool m_connected = false;
    QString m_engineVersion;
    QJsonObject m_state;
    QVariantList m_sessions;
    QVariantMap m_spotify;
    QVariantMap m_audio;
    QJsonObject m_deck;
    double m_pos = 0, m_fade = 0, m_clock = 0;
};
