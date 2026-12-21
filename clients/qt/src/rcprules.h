#pragma once
// The operator rules of the RCP In-game screen, apart from the screen so they can be tested: the same as the web
// screen's (clients/rcp-web/app.js, requirements/05-rw-rcp-web.md). `channels` is the state's channel map
// ({"1": {"duck": 1.0, "layers": {"60": lane}}}), a lane as SUBSCRIBE and INFO give it.

#include <QJsonObject>
#include <QList>
#include <QString>
#include <QStringList>

namespace RcpRules {

/// Is any channel ducked?
bool anyDucked(const QJsonObject &channels);
/// Announce: duck every channel to `pct` %, or bring every channel back when one is ducked.
QStringList announceCommands(const QJsonObject &channels, int pct);
/// The lanes that sound or are covered (also paused), as "ch-layer", the lowest layer first on each channel.
QStringList stoppableLanes(const QJsonObject &channels);
/// Stop music: each of them fades out, the lowest layer first (a covered lane goes before the one above it).
QStringList stopCommands(const QJsonObject &channels);
/// Stop now: each of them cut at once.
QStringList stopNowCommands(const QJsonObject &channels);
/// STOP commands once per lane, the lowest layer first on each channel.
QStringList stopOrder(const QStringList &commands);
/// Sound effects (channel 2) play ALONGSIDE: " ALONGSIDE" or "".
QString alongside(const QString &addr);
/// A tap on a pad: a playing pad stops (as Stop music does); any other plays.
QString padCommand(const QString &state, const QString &addr);
/// Only read marks and output mutes (both idempotent) are sent again by themselves after a reconnect; music
/// commands wait for the operator.
bool resendsItself(const QString &command);
/// New game: the session loaded, FRESH, else SESSION NEW. `session` is {"name", "modified"} or empty.
QString newGameCommand(const QJsonObject &session);

/// Sound-effect pads (presets): lanes 2-20 and up on channel 2; 2-10 is the Crowd SFX slot pad.
constexpr int PresetChannel = 2, PresetFrom = 20;
bool isPreset(int channel, int layer);
/// A preset's one sound: its cue, else the last it played (Played is newest first), else what plays.
QString presetClip(const QJsonObject &lane);
/// A tap on a preset: stop it while it plays, else play its one sound by name, ALONGSIDE; empty when it has none.
QString presetCommand(const QJsonObject &lane, const QString &addr);

/// The pad column: slot pads get 130 to 245 px a row; the preset row (54 px) only when they keep 130 px.
constexpr int SlotMin = 130, SlotMax = 245, PresetRow = 54, PadGap = 12, PresetW = 160;
struct PadLayout {
    bool show;
    int slotH;
    int across;
};
PadLayout padLayout(int h, int w, int rows, int presets);

/// The Game sheet's default height: 5 event rows, 4 on windows under 800 px tall.
int sheetDefaultHeight(int windowHeight);
/// "Lastname, First" (as OVR writes coaches and officials) → "First Lastname".
QString personName(const QString &name);

struct LineupRow {
    /// The read mark's key: "#19" (a number, never a name), "c0" for a coach.
    QString key;
    QString number; // empty for a coach
    QString name;
    QString pos;
};
struct LineupGroup {
    QString label;
    QList<LineupRow> rows;
};
/// A team's line-up in read-out order: goalies, line 1, 2, 3…, players without a line, coaches last; within a line
/// the forwards before the defence.
QList<LineupGroup> readoutOrder(const QJsonObject &team);
/// "ready" when OVR has the line-up; else "missing" from 10 min before the start (`start` ms, -1 unknown), "pending".
QString lineupState(const QJsonObject &team, qint64 start, qint64 now);
/// A game's start today from "HH:MM", in ms since the epoch; -1 when it is not a time.
qint64 startOf(const QString &hhmm, qint64 now);

/// A small stable hash of a string (as the web screen's, so a song gets the same picture there and here).
quint32 hash(const QString &s);
/// The now-playing waveform: n bar heights (18–90 %), the same for the same clip.
QList<int> waveBars(const QString &clip, int n);
/// A clip's title from its name: "goals/rock-the-rink" → "Rock The Rink".
QString title(const QString &clip);
/// m:ss
QString mmss(qint64 ms);

/// What a slot pad shows: its state (playing, suspended, cued, empty), its song and the word for the state.
struct LaneView {
    QString st;
    QString clip;
    QString label;
};
LaneView laneView(const QJsonObject &lane);
/// Has the lane played this clip already (its cover is gray then)?
bool played(const QJsonObject &lane, const QString &clip);
/// The game clock within its period: `clock` is the total time ("27:00" is 7:00 into the 2nd period).
QString clockInPeriod(const QString &clock, const QJsonValue &period);
/// "mm:ss" → seconds; -1 when it is not one.
int seconds(const QString &mmss);

/// A pad's pictogram and its colour's name, by the lane's name.
QPair<QString, QString> slotIcon(const QString &name);
QPair<QString, QString> presetIcon(const QString &name);

/// The sound outputs: a channel's standby (#60), as the web screen's standbyPlan. A channel's `outputs` is
/// [{output, name, state, muted, error}]; the first is its main output, the others standbys.
struct StandbyLost {
    bool any = false;    // a channel is not heard: its unmuted outputs are lost or missing
    QString from, state, error;
    QString to;          // the first muted output that is ok; empty: no standby (the usual lost banner)
    QStringList cmds;    // unmute the standby, then mute the lost outputs, for every channel losing the same one
};
struct StandbyOn {
    bool any = false;    // a channel is heard on a standby while its main output is muted
    QString main, mainState, on;
    bool back = false;   // the main output is ok again: switching back is offered (never done by itself)
    QStringList cmds;    // unmute the main output, then mute the standby
};
struct StandbyPlan {
    StandbyLost lost;
    StandbyOn standby;
};
StandbyPlan standbyPlan(const QJsonObject &channels);

} // namespace RcpRules
