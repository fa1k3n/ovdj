#pragma once
// The desktop app's other views on OVCP (#23): Planning, Tracks, Sessions and the server's part of Settings, in their
// present look, from the server's state only (through OvcpGame, which keeps the lanes up to date) and the app's one
// OVCP connection. No layer numbers, channels or OVCP terms reach the screen: lanes are shown by their names.

#include <QJsonArray>
#include <QHash>
#include <QJsonObject>
#include <QObject>
#include <QSet>
#include <QStringList>
#include <QVariantList>
#include <QVariantMap>
#include <functional>
#include <optional>

#include "ovcprules.h"

class OvcpClient;
class OvcpGame;
struct OvcpMessage;

class OvcpViews : public QObject {
    Q_OBJECT
    /// `then` is the lane's hand-over (#220): {to, name, beat, onBeat, n (beats or ms), how, says, can}, empty without one; `with` the
    /// lanes that start with it.
    /// Every lane, as In-game orders them (sound effects last): {addr, name, icon, color, pad, auto, loop, shuffle, resume,
    /// mix (ms), beats (it mixes on the beat, #529; else 0), meets and meetsHow (how what is next will go over), show (in In-game and on the deck), played, total, sounds (its song is what the arena hears, or would without
    /// a pause: not one only previewed, nor one that another lane covers),
    /// mixes: [{st, name, missing, meets and meetsSays (how it comes in on such a lane), songs: [{clip, st}]}], what one press plays each (#98),
    /// songs: [{key, clip, title, artist, src, st, entry, start, end, length, missing}]}; `end` is the song's end point
    /// on the lane in s, 0 when it plays to its end.
    Q_PROPERTY(QString undoes READ undoes NOTIFY editsChanged)
    Q_PROPERTY(QString redoes READ redoes NOTIFY editsChanged)
    Q_PROPERTY(QVariantList lanes READ lanes NOTIFY lanesChanged)
    /// The channels (#264): what the screens call buses (#314), those shown: {ch, name, music: the first the server has,
    /// lanes: their addresses in order}. Lanes in the same bus take turns, buses play together.
    Q_PROPERTY(QVariantList groups READ groups NOTIFY groupsChanged)
    /// The buses the server has and that are not shown (#314): {ch, name}.
    Q_PROPERTY(QVariantList busesLeft READ busesLeft NOTIFY groupsChanged)
    /// The session loaded or saved last: {name, modified}; name empty for one not saved yet.
    Q_PROPERTY(QVariantMap session READ session NOTIFY changed)
    /// SESSION LIST, newest first: {name, saved, game, home, away, homeTeam, awayTeam, songs}; the teams are the names
    /// shown when it was saved, empty when none.
    Q_PROPERTY(QVariantList sessions READ sessions NOTIFY sessionsChanged)
    /// The match's teams: {home, homeCode, away, awayCode, game, ovr}; names empty until set by hand or read from OVR.
    Q_PROPERTY(QVariantMap teams READ teams NOTIFY changed)
    /// How the game is played (#289): {name, label, says, own, periods, minutes, breakMinutes, overMinutes, overtime, shootout}, and every format there is.
    Q_PROPERTY(QVariantMap format READ format NOTIFY changed)
    Q_PROPERTY(QVariantList formats READ formats NOTIFY changed)
    /// What the button for the next period says; "" when there is no further one.
    Q_PROPERTY(QString nextPeriod READ nextPeriod NOTIFY changed)
    /// The site that the game is on, for Settings › Game: {on, site, name, game, connected, polling, text}; `text` says the game chosen.
    /// And what feeds each section: `gametime`, `matchdata`, each with `…Text` (how OVR answers) and `…Warn`.
    Q_PROPERTY(QVariantMap ovr READ ovr NOTIFY changed)
    /// The day's games on that site, after loadGames(): {id, time, home, away, league, arena, status, current}.
    Q_PROPERTY(QVariantList games READ games NOTIFY gamesChanged)
    /// What the game list says instead of games: reading, none today, or why there is no list; empty with games.
    Q_PROPERTY(QString gamesNote READ gamesNote NOTIFY gamesChanged)
    /// Spotify's status as the server has it: {state, user, text, url, redirect, sim, app, device, keep}; state empty when unknown.
    Q_PROPERTY(QVariantMap spotify READ spotify NOTIFY changed)
    /// Whose account plays Spotify's songs, in words; empty while nobody is logged in.
    Q_PROPERTY(QString spotifyAccount READ spotifyAccount NOTIFY changed)
    /// The login, or the one that is begun, is this device's (#733); on any computer but a portable box it is everybody's.
    Q_PROPERTY(bool spotifyMine READ spotifyMine NOTIFY changed)
    /// Each song's own level (#92), dB, by clip; a song not here is at 0 dB.
    Q_PROPERTY(QVariantMap gains READ gains NOTIFY changed)
    Q_PROPERTY(QVariantMap levels READ levels NOTIFY changed)
    /// The clips the last link looked up gave (Planning).
    Q_PROPERTY(QStringList linked READ linked NOTIFY linkedChanged)
    /// Why the last link gave no songs; empty while it is looked up, and when it gave some.
    Q_PROPERTY(QString linkSays READ linkSays NOTIFY linkedChanged)
    Q_PROPERTY(QVariantMap songFilter READ songFilter NOTIFY songsChanged)
    Q_PROPERTY(QVariantList styles READ styles NOTIFY songsChanged)
    Q_PROPERTY(int songsRev READ songsRev NOTIFY songsChanged)
    /// The songs' sponsors (#403), by clip: what the arena hears of them is in the sponsor report.
    Q_PROPERTY(QVariantMap sponsors READ sponsors NOTIFY changed)
    /// Each song's own in and out points (#122), by clip: {in, out} in s, 0 for none.
    Q_PROPERTY(QVariantMap points READ points NOTIFY changed)
    /// The song Media had last, to begin with when nothing plays (#138); empty at start.
    /// The Set list's chosen lane (#265): the one started last for the arena, or one clicked after that.
    Q_PROPERTY(QString chosenLane READ chosenLane WRITE chooseLane NOTIFY chosenLaneChanged)
    Q_PROPERTY(QString mediaSong MEMBER m_mediaSong NOTIFY mediaSongChanged)
    /// The lane with the ring in Media, that E adds to (#132); empty at start.
    Q_PROPERTY(QString mediaLane MEMBER m_mediaLane NOTIFY mediaLaneChanged)
    /// A lane sounds, is paused or is covered.
    Q_PROPERTY(bool playing READ playing NOTIFY changed)
    /// Two songs, or two start points of one, to choose between in the headphones (#90): {a, b, on}; a and b are {clip, title,
    /// sec}, empty when not set, and `on` is the one heard, "a", "b" or "".
    Q_PROPERTY(QVariantMap ab READ ab NOTIFY abChanged)
    /// The score bar of the header: {home, away, homeCode, awayCode, top, clock}.
    Q_PROPERTY(QVariantMap score READ score NOTIFY scoreChanged)

public:
    OvcpViews(OvcpClient *client, OvcpGame *game, QObject *parent = nullptr);

    QVariantList lanes() const { return m_lanes; }
    QVariantList groups() const { return m_groups; }
    QVariantList busesLeft() const { return m_busesLeft; }
    QString chosenLane() const { return m_chosenLane; }
    void chooseLane(const QString &addr); // the operator's click
    QVariantMap session() const;
    QVariantList sessions() const;
    QVariantMap teams() const;
    QVariantMap format() const;
    QVariantList formats() const;
    QString nextPeriod() const;
    QVariantMap ovr() const;
    QVariantList games() const { return m_games; }
    QString gamesNote() const { return m_gamesNote; }
    QVariantMap spotify() const;
    QString spotifyAccount() const;
    bool spotifyMine() const;
    QVariantMap points() const;
    QVariantMap gains() const;
    QVariantMap sponsors() const;
    QVariantMap levels() const;
    bool playing() const;
    QVariantMap score() const;

    // ---- Planning ----
    // The plan is every mix of the lane in order, whether it has played or not; only the one that plays is held fast.
    /// A click on a mix (its place in the lane's `mixes`): it is the next one played, and the order stays.
    Q_INVOKABLE void makeMixNext(const QString &addr, int mix);
    /// Moves a mix, whole, before mix `before` of a lane (the same or another).
    Q_INVOKABLE void moveMix(const QString &addr, int mix, const QString &to, int before);
    /// Under a lane's name (#135): "4 songs · 5:40", or "· loops". While it plays what is left is laneLeft()'s.
    /// `brief`: where there is little room, the number of songs is left out when there is more to say than the total.
    Q_INVOKABLE QString laneNote(const QString &addr, bool brief) const;
    /// What is left of a lane now, "2:15 left"; empty for one that loops.
    Q_INVOKABLE QString laneLeft(const QString &addr) const;
    Q_INVOKABLE void removeMix(const QString &addr, int mix);
    /// Puts a song before mix `before` of a lane.
    Q_INVOKABLE void dropSong(const QString &clip, const QString &to, int before);
    /// All songs of the link (#922), in its order; one step back takes them all away.
    Q_INVOKABLE void dropLinked(const QString &to, int before);
    // ---- the song list (#134), Media's and the Set list's
    /// The songs of the music folder and the Spotify tracks known, those with every word of `text` (all without words) that
    /// the filter lets through, or, whatever the filter, what the link in it gave: {clip, title, name, artist, more, length,
    /// style, tempo, spotify, venue, away, check, track}. `sort`: "name", "artist", "length", "tempo" or "added", else as the server has them; `down`:
    /// the other way. What a song has no value for comes last, both ways.
    Q_INVOKABLE QVariantList library(const QString &text, const QString &sort = {}, bool down = false) const;
    /// How many songs there are, whatever the filter.
    Q_INVOKABLE int librarySize() const;
    QStringList allSongs() const;
    /// What the list is narrowed to, only what is set: `from` "file", "venue" or "spotify"; `styles`, "" for songs without one;
    /// `tempoFrom`, `tempoTo`, `lengthFrom`, `lengthTo` (s); `used` "in" or "out" of the lanes. Not kept for the next start:
    /// songs would seem to be gone.
    QVariantMap songFilter() const { return m_filter; }
    Q_INVOKABLE void setSongFilter(const QString &what, const QVariant &value);
    Q_INVOKABLE void clearSongFilter();
    /// Every style there is, the most used first: {name, count}; the songs without one last, named "".
    QVariantList styles() const;
    /// Goes up when the songs, what is known of them, or the filter change.
    int songsRev() const { return m_songsRev; }
    /// Asks the server for a link's tracks; they come in `linked`.
    Q_INVOKABLE void lookUp(const QString &link);
    QStringList linked() const { return m_linked; }
    QString linkSays() const { return m_linkSays; }
    // the timeline (#98): `entry` is the song's place in the lane's plan, 1 the first; times in seconds
    /// The part of the song that plays.
    Q_INVOKABLE void setPart(const QString &addr, int entry, double start, double end);
    /// How it follows the song before it: "cut", "mix", "delay" (of `sec`), or "end": it waits for a press.
    /// A crossfade lies over the middle of the cut, and what takes it away puts the cut back (#341).
    Q_INVOKABLE void setJoin(const QString &addr, int entry, const QString &kind, double sec);
    /// Where a crossfade of `sec` before this song would lie: {sec, how long it can be; over, past the cut; end, of the song
    /// before, and start, of this one, with it; note, why it is not in the middle of the cut, or empty}.
    Q_INVOKABLE QVariantMap crossing(const QString &addr, int entry, double sec) const;
    /// The same for the one that is there, with its beginning moved `by` seconds.
    Q_INVOKABLE QVariantMap crossingBy(const QString &addr, int entry, double by) const;
    /// Every song of a mix (its place in the lane's `mixes`) waits for a press of its own; each keeps its part.
    Q_INVOKABLE void cutSong(const QString &addr, int entry, double start, double at, double end);
    /// Every song of a mix waits for its own press.
    Q_INVOKABLE void unmix(const QString &addr, int mix);
    /// The fade-out at its end; never so short that it is a pop.
    Q_INVOKABLE void setFade(const QString &addr, int entry, double sec);
    /// Moves one song without the rest of its mix; `joined`: into a mix, else one of its own.
    Q_INVOKABLE void moveAlone(const QString &addr, int entry, const QString &to, int at, bool joined);
    /// Two parts of a song, the second (`entry`) right after the first with a clean cut, are one song again (#315).
    Q_INVOKABLE void healCut(const QString &addr, int entry);
    /// An entrance (#453): what the next press of a lane plays is this sting, if any, and this theme straight after it. A song that is in
    /// it already keeps its part; the lane's other songs stay after it.
    Q_INVOKABLE void setEntrance(const QString &addr, const QString &sting, const QString &theme);
    Q_INVOKABLE void insertSong(const QString &clip, const QString &to, int at, bool joined);
    /// The song goes; what is left of its mix stays one.
    Q_INVOKABLE void removeAlone(const QString &addr, int entry);
    /// Hears the mix from this song on, from `sec` in it (below 0: from its start), and changes nothing.
    Q_INVOKABLE void listen(const QString &addr, int entry, double sec);
    /// `bars` numbers, 0 to 100, along a part of a file: 0 where the server has not answered yet (`waveformsChanged`).
    /// Empty for Spotify.
    Q_INVOKABLE QVariantList wavePart(const QString &clip, double from, double to, int bars);
    /// Moves a song to another place in the plan.
    Q_INVOKABLE void moveSong(const QString &addr, int from, int to);
    Q_INVOKABLE void removeSong(const QString &addr, int entry);
    /// New game: every pad from the first song of its plan, the match from 0–0 (`SESSION RESTART`).
    /// The Set list's undo (#315): every edit of songs, and lanes moved, since it was opened. One that would change a song that plays is
    /// refused, and it ends at a lane that was changed from elsewhere.
    Q_INVOKABLE void forgetEdits();
    Q_INVOKABLE void undo() { step(m_undo); }
    Q_INVOKABLE void redo() { step(m_redo); }
    QString undoes() const { return m_undo.isEmpty() ? QString() : m_undo.last().what; }
    QString redoes() const { return m_redo.isEmpty() ? QString() : m_redo.last().what; }
    /// A lane was moved from the place `wasAt` of a bus to another place, and maybe another bus, which gives it a new address.
    void lanePlaced(const QString &addr, int wasAt, const QString &as, int at);
    Q_INVOKABLE void newGame();
    /// Something plays, waits or is paused, so that the server would refuse a new game: said at the first press (#355).
    Q_INVOKABLE bool newGameWaits();

    // ---- Media (#122) ----
    /// A song's own in or out point, s: what it has when it is added to any lane. At 0, or at the song's end: none.
    Q_INVOKABLE void setIn(const QString &clip, double sec);
    Q_INVOKABLE void setOut(const QString &clip, double sec);
    /// Both at once (#132); an out point of 0, or at the song's end: none.
    Q_INVOKABLE void setPoints(const QString &clip, double in, double out);
    /// Moves them by `deltaSec`; the out point from the song's end when it has none.
    Q_INVOKABLE void nudgeIn(const QString &clip, double deltaSec);
    Q_INVOKABLE void nudgeOut(const QString &clip, double deltaSec);
    // ---- A song's own level (#92) ----
    /// Sets it, dB, −20 to +10 to a tenth; 0 is none (`GAIN clip NONE`).
    Q_INVOKABLE void setGain(const QString &clip, double db);
    /// Moves it by `deltaDb`.
    Q_INVOKABLE void nudgeGain(const QString &clip, double deltaDb);
    /// Whose song it is; empty: nobody's. A sponsor there already is, written with other capitals, is that one.
    Q_INVOKABLE void setSponsor(const QString &clip, const QString &name);
    /// The points between which it moves (#133), [[ms, dB], …], all of them; an empty list: none.
    Q_INVOKABLE void setLevels(const QString &clip, const QVariantList &points);

    // ---- Tracks ----
    /// Adds a Spotify link (a track, album or playlist) or a song of the music folder to a lane; false when the text
    /// is neither.
    Q_INVOKABLE bool add(const QString &addr, const QString &text);
    /// Songs of the music folder whose name or folder has every word of `text`: {clip, title, folder, length}.
    Q_INVOKABLE QVariantList findSongs(const QString &text, int most) const;
    /// Moves a song's start point on a lane by `deltaSec`.
    Q_INVOKABLE void nudgeStart(const QString &addr, const QString &clip, double deltaSec);
    /// The song playing on the lane starts from where it is now, next time.
    Q_INVOKABLE void startAtPlayhead(const QString &addr, const QString &clip);
    /// The lane plays this song now (its position, s), or -1.
    Q_INVOKABLE double playhead(const QString &addr, const QString &clip) const;
    /// Plays the song on its lane from its start point to its end point, as it will play, without marking it played.
    Q_INVOKABLE void preview(const QString &addr, const QString &clip);
    /// The song goes on from `sec` when it plays on the lane; else it is previewed from there. Its start point stays.
    Q_INVOKABLE void playFrom(const QString &addr, const QString &clip, double sec);
    /// A song's start and end point on a lane, s; an end at the song's length or past it: to its end.
    Q_INVOKABLE void setStart(const QString &addr, const QString &clip, double sec);
    Q_INVOKABLE void setEnd(const QString &addr, const QString &clip, double sec);
    /// Stop the lane's preview (`STOP lane`), only while it previews (#82).
    Q_INVOKABLE void stopPreview(const QString &addr);
    /// A song as it is written for the operator: the artist and the name.
    Q_INVOKABLE QString songTitle(const QString &clip) const;
    /// How long a song is, s; 0: not known.
    Q_INVOKABLE double songLength(const QString &clip) const;
    /// The song can be played: a file that is there, or a streaming track. While the songs are not read yet none is missing.
    Q_INVOKABLE bool hasSong(const QString &clip) const;
    // ---- A/B (#90)
    QVariantMap ab() const;
    /// Sets side "a" or "b".
    Q_INVOKABLE void abSet(const QString &side, const QString &clip, double sec);
    /// Hears the other one, from its start point.
    Q_INVOKABLE void abSwitch();
    /// Keeps the one heard: where it began is the song's in point from now. Gives its clip; "" when none is heard.
    Q_INVOKABLE QString abKeep();
    Q_INVOKABLE void abClear();
    /// Moves a song's end point on a lane by `deltaSec`; from the song's end when it has none.
    Q_INVOKABLE void nudgeEnd(const QString &addr, const QString &clip, double deltaSec);
    /// The song playing on the lane stops where it is now, next time.
    Q_INVOKABLE void endAtPlayhead(const QString &addr, const QString &clip);
    /// The song plays to its end again.
    Q_INVOKABLE void clearEnd(const QString &addr, const QString &clip);

    // ---- Sessions ----
    Q_INVOKABLE void sessionSave(const QString &name, bool overwrite);
    /// Loads a session; with music playing, it is stopped at once first (the operator clicked twice).
    Q_INVOKABLE void sessionLoad(const QString &name, bool fresh);
    Q_INVOKABLE void sessionDelete(const QString &name);
    /// The teams by hand, for a game OVR does not report; a short form left empty is made from the name.
    Q_INVOKABLE void useFormat(const QString &name);
    /// `over`: minutes, 0 for none, -1 when its length is not known.
    Q_INVOKABLE void saveFormat(const QString &name, int periods, int minutes, int breakMinutes, int over, bool shootout);
    Q_INVOKABLE void removeFormat(const QString &name);
    Q_INVOKABLE void setTeams(const QString &homeName, const QString &homeCode, const QString &awayName, const QString &awayCode);

    // ---- Settings: the game on its site ----
    /// The game is on this site (#467). What is fed by another one follows; with nothing fed it is only remembered here.
    Q_INVOKABLE void setSite(const QString &site);
    /// Reads the day's games from the server (it may ask the site, up to 8 s).
    Q_INVOKABLE void loadGames();
    Q_INVOKABLE void chooseGame(const QString &id);
    /// What feeds a section of the match (#191): "gametime" or "matchdata", from "ovr", "profixio", "genius" or "off".
    Q_INVOKABLE void setFeed(const QString &section, const QString &adapter);

    // ---- Settings: Spotify ----
    Q_INVOKABLE void spotifyLogin();
    /// Let the server fetch what its browser lacks for Spotify, Google's Widevine (SP-18).
    Q_INVOKABLE void spotifyFetch();
    Q_INVOKABLE void spotifyCode(const QString &url);
    Q_INVOKABLE void spotifyLogout();
    /// On a box: keep the login over a restart, or not.
    Q_INVOKABLE void spotifyKeep(bool on);
    /// The Client ID of the owner's Spotify app.
    Q_INVOKABLE void spotifyApp(const QString &id);

    // ---- the header's score bar ----
    Q_INVOKABLE void changeScore(const QString &side, int delta);
    Q_INVOKABLE void periodNext();

    /// Each command sent, for the tests.
    QStringList sent;

signals:
    void changed();
    void editsChanged();
    /// An undo moves a lane: to the place `at` of a bus.
    void placeLane(const QString &addr, int ch, int at);
    void lanesChanged();
    void groupsChanged();
    void sessionsChanged();
    void gamesChanged();
    void scoreChanged();
    void abChanged();
    void waveformsChanged();
    void linkedChanged();
    void songsChanged();
    void chosenLaneChanged();
    void mediaSongChanged();
    void mediaLaneChanged();
    void toast(const QString &text);
    /// SESSION SAVE refused as the name is taken: "Replace it" is offered.
    void nameTaken(const QString &name);
    /// A session was saved under this name.
    void saved(const QString &name);
    /// The sign-in page to open in the browser (after Log in).
    void openLogin(const QString &url);

private:
    using Then = std::function<void(const OvcpMessage &)>;
    void send(const QString &cmd, const QString &what, Then then = {});
    /// A song's level asked for (#180), until the server has told it: quick steps go on from it. `open` commands are unanswered.
    struct AskedGain {
        double db = 0;
        int open = 0;
    };
    QHash<QString, AskedGain> m_askedGains;
    /// Says it when the server refused.
    void refusal(const OvcpMessage &m, const QString &what);
    /// A refusal's reason in words, else its head.
    static QString reason(const OvcpMessage &m);
    QString linkRefused(const OvcpMessage &m, const QString &other) const;
    void build();
    QJsonObject lane(const QString &addr) const;
    /// `POINTS clip IN|OUT ms`, NONE at 0.
    void sendPoints(const QString &clip, const QString &which, qint64 ms);

    /// Parts of files, by "length ms:which:clip".
    QHash<QString, QVariantList> m_parts;
    /// What can be undone: the plans of the lanes it changed, before and after; or a lane's place.
    struct Edit {
        QString what;
        QMap<QString, QJsonArray> was, is;
        QString lane;
        int wasCh = 0, wasAt = 0, ch = 0, at = 0;
    };
    QList<Edit> m_undo, m_redo;
    std::optional<Edit> m_edit; // the one under way; those begun before it is answered are of it
    QMap<QString, QJsonArray> m_goal; // what the undo under way leads to
    QJsonObject m_told;        // the lanes as the server gave them last
    int m_open = 0;            // looks not answered yet
    int m_round = 0;           // what was sent before the edits were forgotten counts no more
    QList<bool> m_asked;       // undo (true) and redo pressed meanwhile
    std::optional<Edit> m_moving; // the lane move that an undo or a redo asked for
    /// Commands that change these lanes' songs, as one edit.
    void edit(const QStringList &lanes, const QStringList &cmds, const QString &what);
    /// Asks the server how the lanes are, after all that was sent before; `then` has them in laneNow().
    void look(std::function<void()> then = {});
    void settled();
    void step(QList<Edit> &from);
    void stepNow(bool back);
    QJsonObject laneNow(const QString &addr) const;
    void replace(const QString &addr, int entry, const QJsonObject &e, const QString &what);
    void setPlan(const QString &addr, const QJsonArray &to, const QString &what);
    /// How much there is of a song on a lane, for a crossfade.
    OvcpRules::Room roomOn(const QString &addr) const;
    /// A song and the one before it as they are with a cut between them; `held`: the first plays, and is not changed.
    struct Meeting {
        QJsonObject a, b;
        OvcpRules::Room room;
        bool held = false;
    };
    std::optional<Meeting> meeting(const QString &addr, int entry) const;
    QStringList m_linked;
    QString m_linkSays;
    /// The link is asked about, and nothing has come.
    bool m_linkOpen = false;
    /// And nothing will, as the connection is gone: it is asked about again at the next one.
    bool m_linkLost = false;
    void askLink(bool again);
    QVariantMap m_filter;
    int m_songsRev = 0;
    void songsNews();
    /// Every song in some lane.
    QSet<QString> used() const;
    QString m_chosenLane;
    bool m_clicked = false;            // the operator chose it, after what plays was started
    QHash<QString, bool> m_running;    // the lanes that run for the arena: whether each is heard, or covered or between two songs
    void followLanes();
    QString m_mediaSong, m_mediaLane;
    struct Side {
        QString clip;
        double sec = 0;
        bool operator==(const Side &) const = default;
    };
    Side m_a, m_b;
    QString m_abOn;
    QString m_link;
    /// The mixes of a lane, from its state now.
    QList<OvcpRules::LaneMix> mixesOf(const QString &addr) const;
    /// The place in the plan of what is put before a mix (one past the last: at the end).
    int placeBefore(const QString &addr, int mix) const;
    OvcpClient *m_client;
    OvcpGame *m_game;
    QVariantList m_lanes, m_groups, m_busesLeft;
    /// MATCH GAMES as last read, and what to say instead of a list.
    QString m_site; // chosen here while no site feeds anything: Engine hears of it with the first section
    void forgetGames();
    void readGames();
    QJsonArray m_gameRows;
    QVariantList m_games;
    QString m_gamesNote;
    void buildGames();
};
