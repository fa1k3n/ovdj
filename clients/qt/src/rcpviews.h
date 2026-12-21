#pragma once
// The desktop app's other views on RCP (#23): Planning, Tracks, Sessions and the server's part of Settings, in their
// present look, from the server's state only (through RcpGame, which keeps the lanes up to date) and the app's one
// RCP connection. No layer numbers, channels or RCP terms reach the screen: lanes are shown by their names.

#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QStringList>
#include <QVariantList>
#include <QVariantMap>
#include <functional>

class RcpClient;
class RcpGame;
struct RcpMessage;

class RcpViews : public QObject {
    Q_OBJECT
    /// Every lane, as In-game orders them (sound effects last): {addr, name, icon, color, pad, auto, played, total,
    /// songs: [{key, clip, title, artist, src, st, entry, start, length, missing}]}.
    Q_PROPERTY(QVariantList lanes READ lanes NOTIFY lanesChanged)
    /// The session loaded or saved last: {name, modified}; name empty for one not saved yet.
    Q_PROPERTY(QVariantMap session READ session NOTIFY changed)
    /// SESSION LIST, newest first: {name, saved, game, home, away}.
    Q_PROPERTY(QVariantList sessions READ sessions NOTIFY sessionsChanged)
    /// The match's teams: {home, homeCode, away, awayCode, ovr}; names empty until a game is read.
    Q_PROPERTY(QVariantMap teams READ teams NOTIFY changed)
    /// Spotify's status as the server has it: {state, user, text, url, redirect, sim}; state empty when unknown.
    Q_PROPERTY(QVariantMap spotify READ spotify NOTIFY changed)
    /// A lane sounds, is paused or is covered.
    Q_PROPERTY(bool playing READ playing NOTIFY changed)
    /// The score bar of the header: {home, away, homeCode, awayCode, top, clock}.
    Q_PROPERTY(QVariantMap score READ score NOTIFY scoreChanged)

public:
    RcpViews(RcpClient *client, RcpGame *game, QObject *parent = nullptr);

    QVariantList lanes() const { return m_lanes; }
    QVariantMap session() const;
    QVariantList sessions() const;
    QVariantMap teams() const;
    QVariantMap spotify() const;
    bool playing() const;
    QVariantMap score() const;

    // ---- Planning ----
    /// A click on a song: a waiting one becomes the cue (the next one played); a played one is cued again.
    Q_INVOKABLE void makeNext(const QString &addr, const QString &st, int entry, const QString &clip);
    Q_INVOKABLE void moveSong(const QString &addr, int from, int to);
    Q_INVOKABLE void removeSong(const QString &addr, int entry);
    Q_INVOKABLE void setAuto(const QString &addr, bool on);
    /// Every slot pad's waiting songs in a new random order (the cue stays).
    Q_INVOKABLE void reshuffle();
    /// New game: the session loaded again FRESH, else SESSION NEW.
    Q_INVOKABLE void newGame();

    // ---- Tracks ----
    /// Adds a Spotify link (a track, album or playlist) or a song of the music folder to a lane; false when the text
    /// is neither.
    Q_INVOKABLE bool add(const QString &addr, const QString &text);
    /// Moves a song's start point on a lane by `deltaSec`.
    Q_INVOKABLE void nudgeStart(const QString &addr, const QString &clip, double deltaSec);
    /// The song playing on the lane starts from where it is now, next time.
    Q_INVOKABLE void startAtPlayhead(const QString &addr, const QString &clip);
    /// The lane plays this song now (its position, s), or -1.
    Q_INVOKABLE double playhead(const QString &addr, const QString &clip) const;

    // ---- Sessions ----
    Q_INVOKABLE void sessionSave(const QString &name, bool overwrite);
    /// Loads a session; with music playing, it is stopped at once first (the operator clicked twice).
    Q_INVOKABLE void sessionLoad(const QString &name, bool fresh);
    Q_INVOKABLE void sessionDelete(const QString &name);

    // ---- Settings: Spotify ----
    Q_INVOKABLE void spotifyLogin();
    Q_INVOKABLE void spotifyCode(const QString &url);
    Q_INVOKABLE void spotifyLogout();

    // ---- the header's score bar ----
    Q_INVOKABLE void changeScore(const QString &side, int delta);
    Q_INVOKABLE void periodNext();

    /// Each command sent, for the tests.
    QStringList sent;

signals:
    void changed();
    void lanesChanged();
    void sessionsChanged();
    void scoreChanged();
    void toast(const QString &text);
    /// SESSION SAVE refused as the name is taken: "Replace it" is offered.
    void nameTaken(const QString &name);
    /// A session was saved under this name.
    void saved(const QString &name);
    /// The sign-in page to open in the browser (after Log in).
    void openLogin(const QString &url);

private:
    using Then = std::function<void(const RcpMessage &)>;
    void send(const QString &cmd, const QString &what, Then then = {});
    /// A refusal's reason in words, else its head.
    static QString reason(const RcpMessage &m);
    void build();
    QJsonObject lane(const QString &addr) const;

    RcpClient *m_client;
    RcpGame *m_game;
    QVariantList m_lanes;
};
