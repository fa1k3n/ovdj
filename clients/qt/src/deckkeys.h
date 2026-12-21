#pragma once
// The Stream Deck XL's keys (requirements/04-sd-stream-deck.md, SD-03 to SD-06, SD-13 to SD-19): what each of the 32
// keys shows and sends, worked out from the RCP state alone, as the In-game screen has it (RcpGame: the lanes with
// the duck of the last MIXER event, the match, the session, where each song is). The lane pads follow the web
// screen's rules (clients/rcp-web/app.js); the commands are RcpRules'.
//
//  0  1  2  3  4  5  6  7    lane pads (every lane but the sound-effect pads), by channel, the highest layer first
//  8  9 10 11 12 13 14 15    Stop music, Pause/Resume, Announce | now playing: lane, title, time left | · | Stop now
// 16 17 18 19 20 21 22 23    Home +1, Home −1, score, Away +1, Away −1, clock, period, New game (hold)
// 24 25 26 27 28 29 30 31    more lane pads, then the sound-effect pads (lanes set PAD ON)

#include <QHash>
#include <QJsonObject>
#include <QList>
#include <QMap>
#include <QString>
#include <QStringList>
#include <functional>
#include <optional>

namespace Deck {

constexpr int Cols = 8, Rows = 4, Keys = Cols * Rows;
/// The skins a deck is drawn in (the desktop client's, skins.json).
inline const QStringList Skins{"lcars", "solarized-dark", "solarized-light"};
/// The built-in lane icons of RCP (`ICON name`, rcp/src/gametype.rs), which the deck draws with its own pictures.
inline const QStringList Icons{"music", "crowd", "mic", "puck", "net", "pause", "whistle", "bolt", "burst",
                               "horn", "drum", "bell", "loop", "trophy", "swap", "flag", "star", "clock"};

/// What a key shows. Colours are skin tokens (`home`, `acc`, …) or a lane's own `#rrggbb`.
struct Face {
    QString label;
    /// A second, smaller line: the song cued, a hint.
    QString sub;
    /// Large text, for numbers: the score, the clock, time left.
    QString big;
    /// An icon name of the deck's set, one of RCP's lane icons, or a lane's own SVG path data.
    QString icon;
    QString color;
    /// Lit: the lane that plays, a switch that is on.
    bool lit = false;
    /// Gray: nothing to act on.
    bool gray = false;
    /// Acts only when held for two seconds.
    bool hold = false;
    /// Pressing it does something.
    bool press = false;

    bool blank() const { return label.isEmpty() && big.isEmpty() && icon.isEmpty(); }
    bool operator==(const Face &) const = default;
    QJsonObject json() const;
};

/// A lane's colour: `#rrggbb` in lower case; anything else is none.
std::optional<QString> color(const QString &s);
/// SVG path data for a 24 × 24 box, as RCP lets it through: path commands, numbers, commas and spaces only.
bool pathData(const QString &s);
/// A lane's icon as the deck takes it: a built-in name, or path data; anything else is none.
std::optional<QString> icon(const QString &s);
/// m:ss, rounded up, so 0:00 is the end.
QString mmss(double seconds);

struct Song {
    QString clip;
    qint64 position = 0, length = 0;
    bool paused = false;
};

enum class LaneState { Playing, Paused, Covered, Cued, Empty };

struct Lane {
    int ch = 0, layer = 0;
    QString name;
    std::optional<Song> foreground, suspended;
    /// The cue (entry 1): its clip and length when known.
    std::optional<QPair<QString, qint64>> cue;
    QStringList waiting;
    /// Played, newest first.
    QStringList played;
    std::optional<QString> color, icon;
    /// PAD ON: a sound-effect pad.
    bool pad = false;
    /// The lane as the server gave it.
    QJsonObject json;

    QString addr() const { return QString("%1-%2").arg(ch).arg(layer); }
    LaneState state() const;
    /// The song the pad shows: the one sounding, paused or covered, else the cue (or the first waiting).
    QString clip() const;
    /// A sound-effect pad's one sound: its cue, else the last it played, else what it plays.
    QString presetClip() const;
};

struct Match {
    int home = 0, away = 0;
    /// 0 before the game, 1–3, 4 for overtime.
    int period = 0;
    QString clock;
    QString homeCode, awayCode;
    /// OVR is connected: the score is OVR's and MATCH SET is refused.
    bool ovr = false;
};

/// The server's state as far as the deck shows it.
struct State {
    /// The streaming tracks' own names, by clip; without one a song's name is made from its clip.
    QHash<QString, QString> titles;
    QString title(const QString &clip) const;
    QList<Lane> lanes;
    /// Channel → duck level (1.0: not ducked).
    QMap<int, double> duck;
    Match game;
    /// The session loaded or saved last ({name, modified}), empty for none.
    QJsonObject session;
    /// The channels as the server gave them (the commands are worked out from these).
    QJsonObject channels;
    /// Where a lane's song is now, in ms; by default where the state said it was.
    std::function<qint64(const QString &)> position;
    /// What is left, when the app knows better than the song's own end: a mix's.
    std::function<std::optional<qint64>(const QString &)> mixLeft;

    /// From the state's parts: `channels` ({"1": {"duck", "layers": {…}}}), `match` and `session`. The match's
    /// `connected` (or `ovr` when a bool) says whether OVR has the score.
    static State from(const QJsonObject &channels, const QJsonObject &match, const QJsonObject &session);
    /// The lanes that get a key, in the app's order (its hidden pads left out); none: every lane, as sorted().
    std::optional<QStringList> shown;
    /// By channel, the highest layer first (as the web screen lists them).
    QList<const Lane *> sorted() const;
    const Lane *lane(const QString &addr) const;
    bool ducked() const;
    /// Time left of the song `addr` plays or holds, in ms, when its length is known.
    std::optional<qint64> left(const QString &addr) const;
};

struct Action {
    /// Only after the key has been held for two seconds (the score and New game).
    bool hold = false;
    QStringList commands;
    bool operator==(const Action &) const = default;
};

struct View {
    const State *state;
    /// Connected to the RCP server and subscribed.
    bool connected = true;
    /// Announce lowers the music to this many per cent.
    int announce = 20;
    /// Announce lowers the music only while its key is down.
    bool announceHold = false;
};

enum Key {
    StopMusic = 8, Pause = 9, Announce = 10, NowLane = 11, NowTitle = 12, NowLeft = 13, StopNow = 15,
    HomeUp = 16, HomeDown = 17, Score = 18, AwayUp = 19, AwayDown = 20, Clock = 21, Period = 22, NewGame = 23,
    /// The first key of the bottom row: more lane pads, then the sound-effect pads.
    More = 24,
};

/// The lane on each key, by address (empty for none).
QStringList pads(const State &st);
/// A tap on a lane pad: a playing one stops (fading); any other plays. Empty for nothing to play.
QString padCommand(const Lane &l);
/// The lanes Stop music and Stop now act on, the lowest layer first on each channel.
QStringList stoppable(const State &st);
/// The lane that sounds on top: the first playing one, else the first paused one.
const Lane *top(const State &st);
/// What pressing `key` does now; nullopt for a key that only shows something.
std::optional<Action> action(const View &v, int key);
/// A lane key's pictogram and colour: the lane's own, else picked by its name.
QPair<QString, QString> look(const Lane &l);
QPair<QString, QString> laneLook(const QString &name);
QPair<QString, QString> presetLook(const QString &name);
/// The 32 keys, row by row, left to right.
QList<Face> faces(const View &v);

} // namespace Deck
