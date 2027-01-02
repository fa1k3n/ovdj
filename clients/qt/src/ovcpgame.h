#pragma once
// The In-game screen on OVCP (issue #14, DC-21 to DC-33): what it shows, from the server's state and events only (never
// from its own presses), and what its presses send, through the app's one OVCP connection (OvcpClient). The same
// behaviour as the web screen (clients/ovcp-web, requirements/05-rw-ovcp-web.md); the rules are in OvcpRules.
//
// Lists (pads, Game sheet rows) are KeyedModels, updated in place, so a tap is never lost to a
// redraw (#12). What moves by the second (positions, clocks, "updated N s ago") is redrawn by `ticked`.

#include "ovcprules.h"
#include "shortcuts.h"
#include <optional>
#include "keyedmodel.h"

#include <QHash>
#include <QSet>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QSettings>
#include <QStringList>
#include <QElapsedTimer>
#include <QTimer>
#include <QVariantMap>
#include <functional>

class OvcpClient;
struct OvcpMessage;

class OvcpGame : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool up READ up NOTIFY changed)
    Q_PROPERTY(bool wasUp READ wasUp NOTIFY changed)
    /// The shortcuts that play a lane or run an automation, in the order of F1 to F8; and the others: Announce, Hand over, the stops.
    /// Each has its `sid` (ID) and its cells on In-game's grid (`col`, `row`, `across`, `down`), as Shortcuts has them (#351).
    Q_PROPERTY(KeyedModel *pads READ pads CONSTANT)
    Q_PROPERTY(KeyedModel *buttons READ buttons CONSTANT)
    Q_PROPERTY(int gridRows READ gridRows NOTIFY changed)
    Q_PROPERTY(KeyedModel *events READ events CONSTANT)
    Q_PROPERTY(KeyedModel *lineup READ lineup CONSTANT)
    Q_PROPERTY(QVariantMap now READ now NOTIFY ticked)
    /// "Who scored?" (#402), while it is asked: {addr, name, color, icon, wait (ms until the team's song plays by itself), players: [{number, name, title}]}.
    Q_PROPERTY(QVariantMap asking READ asking NOTIFY askingChanged)
    Q_PROPERTY(QVariantMap score READ score NOTIFY ticked)
    Q_PROPERTY(QStringList arenaChannels READ arenaChannels NOTIFY changed)
    Q_PROPERTY(QVariantMap announce READ announce NOTIFY changed)
    Q_PROPERTY(QVariantMap sound READ sound NOTIFY changed)
    Q_PROPERTY(QVariantMap sheet READ sheet NOTIFY changed)
    Q_PROPERTY(QString live READ live NOTIFY ticked)
    Q_PROPERTY(QStringList undelivered READ undelivered NOTIFY undeliveredChanged)
    /// Songs equally loud (`MIXER ch LOUDNESS`): on, how loud (LUFS), and how far the server is with measuring them.
    Q_PROPERTY(bool loudnessOn READ loudnessOn WRITE setLoudnessOn NOTIFY changed)
    /// The channel the music plays on: the first group (#264).
    Q_PROPERTY(int music READ music NOTIFY changed)
    Q_PROPERTY(int loudness READ loudness WRITE setLoudness NOTIFY changed)
    Q_PROPERTY(QJsonObject loudnessMeasured READ loudnessMeasured NOTIFY changed)
    Q_PROPERTY(QString reading READ reading NOTIFY changed)
    Q_PROPERTY(QString sport READ sport NOTIFY changed) // of the game type loaded (#441), empty when none
    /// What In-game shows of the match, by the game type (#920): the teams, the score and the Game sheet; the period and the clock.
    Q_PROPERTY(bool showsScore READ showsScore NOTIFY changed)
    Q_PROPERTY(bool showsClock READ showsClock NOTIFY changed)
    Q_PROPERTY(int duck READ duck WRITE setDuck NOTIFY duckChanged)
    Q_PROPERTY(QString padText READ padText WRITE setPadText NOTIFY padTextChanged)
    /// When the sound is lost and a standby output is ready (#60): "ask" (the default) or "auto" (switch at once).
    Q_PROPERTY(QString standbyMode READ standbyMode WRITE setStandbyMode NOTIFY standbyModeChanged)
    Q_PROPERTY(QVariantMap edit READ edit NOTIFY changed)
    Q_PROPERTY(int tick READ tick NOTIFY ticked)
    /// The operator's headphones, the server's PFL bus (#215), empty when the venue has none: {lane (its player), clip (what is heard, empty for nothing), from (the
    /// shortcut it is heard for, "" for a song by itself), level and blend (0 to 1: only what is listened to, only the arena), ok, error}.
    Q_PROPERTY(QVariantMap headphones READ headphones NOTIFY changed)
    /// The mixer (#322): {strips: of the buses shown, {ch, name, level (0 to 1, more when another client asked for it), muted,
    /// mutes: the server can, unmeasured: a Spotify song plays, which no meter shows}, master: its level, masters: the server has
    /// one, muted: a bus is muted or the master is all the way down}.
    Q_PROPERTY(QVariantMap mixer READ mixer NOTIFY changed)
    /// What the server's setup lacks, in words ("No shortcuts set up yet"), or empty (#49).
    Q_PROPERTY(QString setupNote READ setupNote NOTIFY changed)
    Q_PROPERTY(bool empty READ empty NOTIFY changed) // channels, and no shortcut on any

    /// The headphones button is on, or the Stream Deck's key held (#215): a press of Play, a shortcut or a song is listened to.
    /// What the server last warned of in plain words (#218), until it is closed.
    Q_PROPERTY(QString warning READ warning NOTIFY changed)
    Q_PROPERTY(bool listening READ listening NOTIFY changed)
    /// The card of a show (#453), empty when there is none: {now, count, has (someone is in the match that is now), next: the match
    /// after it or {}, matches: [{n, name, own (its own name), now, done, people}], people: everyone}, with each of them as
    /// {addr, name, color, clip, title, sting, st, label, came, match, matches}.
    Q_PROPERTY(QVariantMap card READ card NOTIFY changed)
    /// How the next press goes over from what plays (#419), as the server says it: {kind, length (ms), beats, lanes}.
    Q_PROPERTY(QVariantMap transition READ transition NOTIFY changed)

public:
    explicit OvcpGame(OvcpClient *client, QObject *parent = nullptr);

    bool up() const { return m_up; }
    bool wasUp() const { return m_wasUp; }
    KeyedModel *pads() { return &m_pads; }
    KeyedModel *buttons() { return &m_buttons; }
    int gridRows() const { return Shortcuts::rows(shortcutList()) / 2; }
    KeyedModel *events() { return &m_events; }
    KeyedModel *lineup() { return &m_lineup; }
    /// The shortcut that shows this lane; empty for none.
    QVariantMap padOf(const QString &addr) const;
    QVariantMap now() const { return m_now; }
    QVariantMap score() const { return m_score; }
    QVariantMap card() const { return m_cardView; }
    /// The card itself, {people: [lanes], matches: [{name, people}], now (from 1), came: [lanes]}; empty: none. It is this app's own:
    /// the game type's file has people and matches in its "client" part, and this computer remembers it all.
    QJsonObject cardIs() const { return m_card; }
    /// Without how far the show is: what a game type keeps.
    QJsonObject cardPlan() const;
    /// Mended where it does not hold together; without `now` it begins with the first match.
    void setCard(const QJsonObject &card);
    /// There is a card, and the game type is a wrestling show: another desk may have loaded something else.
    bool isShow() const;
    /// The show from its first match, for a new game.
    void cardAgain();
    /// A lane has another place, or none.
    void cardMoved(const QString &from, const QString &to);
    /// This lane is somebody on the card, whose shortcut comes and goes with the matches.
    bool onCard(const QString &addr) const;
    /// Another match is now: nothing plays or stops for it.
    Q_INVOKABLE void goMatch(int n);
    QVariantMap transition() const { return m_transition.toVariantMap(); }
    /// "cut", "crossfade 4000", "beat 8", or "next" in turn: what every press uses until another is armed.
    void arm(const QString &how, const QString &key = "arm");
    /// Whether it is what is armed: a crossfade of a length that no shortcut has is every crossfade's.
    bool armed(const QString &how) const;
    /// This lane hands over now (#273), when it plays and has another to go to.
    bool canHandOver(const QString &addr) const;
    void handOverFrom(const QString &addr);
    QVariantMap announce() const { return m_announce; }
    QVariantMap sound() const { return m_sound; }
    QVariantMap sheet() const { return m_sheet; }
    QString live() const { return m_live; }
    QStringList undelivered() const { return m_nd.keys(); }
    bool loudnessOn() const;
    int loudness() const;
    void setLoudnessOn(bool on);
    void setLoudness(int lufs);
    QJsonObject loudnessMeasured() const { return m_measured; }
    /// How far the server is with the music folder when it reads it for the first time, in words; empty when it is read.
    QString reading() const;
    QString sport() const { return m_sport; }
    bool showsScore() const { return m_show.value("score").toBool(true); }
    bool showsClock() const { return m_show.value("clock").toBool(true); }
    int music() const { return musicChannel().toInt(); }
    int duck() const { return m_duckPct; }
    void setDuck(int pct);
    QString padText() const { return m_padText; }
    void setPadText(const QString &size);
    QString standbyMode() const { return m_standbyMode; }
    void setStandbyMode(const QString &mode);
    /// The sound banner's button: "switch" to the standby, or "back" to the main output (#60).
    Q_INVOKABLE void standbyPress(const QString &which);
    QVariantMap edit() const { return m_edit; }
    int tick() const { return m_tick; }
    QJsonObject channels() const { return m_channels; }
    QVariantMap headphones() const;
    /// The headphones' player, "PFL"; "" without headphones.
    QString ear() const { return m_headphones.isEmpty() ? QString() : QString("PFL"); }
    /// What a desk that listens over the network hears: "PFL", an arena channel's number, or "" when desks are no output.
    QString deskOutput() const;
    /// A lane by its address, the headphones' too.
    QJsonObject lane(const QString &addr) const;
    /// Each song's own in and out points (#122), by clip: {"in": ms, "out": ms}, null for none.
    QJsonObject points() const { return m_points; }
    /// Each song's own level (#92), dB, by clip; a song not here is at 0 dB.
    QJsonObject gains() const { return m_gains; }
    /// The songs' sponsors (#403), by clip.
    QJsonObject sponsors() const { return m_sponsors; }
    /// The points between which a song's level moves (#133), on top of that, by clip: [[ms, dB], …].
    QJsonObject levels() const { return m_levels; }
    /// A lane of the server: "ch-layer" and the lane as SUBSCRIBE gives it.
    struct LaneAt {
        QString addr;
        QJsonObject lane;
    };
    /// Every lane as the screens list them: group by group, the highest layer first, in the operator's
    /// own order where there is one (setPadView).
    QList<LaneAt> orderedLanes() const;
    /// The same as In-game, F1 to F8 and the Stream Deck have them (#353): in the order for use, where there is one. What
    /// covers what is another matter: a lane used all the time is often the lowest.
    QList<LaneAt> shortcuts() const;
    /// The operator's order of the pads and the pads left out of In-game and the Stream Deck (#88): this client's
    /// alone, never the server's, and never what covers what (the layers).
    /// `use`: the order of `shortcuts`; empty, that of the lanes.
    void setPadView(const QStringList &order, const QStringList &hidden, const QStringList &use);
    QStringList padOrder() const { return m_padOrder; }
    QStringList useOrder() const { return m_useOrder; }
    QStringList hiddenPads() const { return m_hiddenPads; }
    /// In-game's shortcuts (#351): this client's alone. None given: one for each lane, as it comes.
    void setShortcuts(const Shortcuts::List &list);
    Shortcuts::List shortcutList() const;
    /// As it comes, with these lanes, for a show or a match.
    Shortcuts::List standardList(const QStringList &lanes) const;
    /// With who is in the entrances now (#453).
    Shortcuts::List shownList() const;
    /// Those of the Stream Deck, and of F1 to F8 but for Next match and Someone else: an entrance with nobody in it keeps its place.
    Shortcuts::List keyShortcuts() const;
    /// Those that play a lane or run an automation, in the order of F1 to F8 and the deck's keys.
    Shortcuts::List padShortcuts() const;
    bool announces(const QString &id) const;
    QString automationName(const QString &id) const;
    /// The lanes that a shortcut would be made for, in their order for use.
    QStringList shownLanes() const;
    /// A shortcut plays this lane.
    bool hasShortcut(const QString &addr) const;
    /// How an automation is called, by its number.
    void setAutomations(std::function<QString(int)> name) { m_automations = std::move(name); }
    /// The buses (channels) shown, of those the server has (#314): this client's alone. None: all of them.
    void setBuses(const QList<int> &shown);
    /// One that has lanes is always shown.
    bool showsBus(int ch) const;
    QString setupNote() const;
    /// Builds what is shown again, in the language chosen now (DC-110).
    void retell() { rebuild(); }
    bool empty() const { return m_up && !m_channels.isEmpty() && !setupNote().isEmpty(); }
    /// The session loaded or saved last ({name, modified}, empty for a new one) and the match, as the server has them.
    QJsonObject session() const { return m_session; }
    QJsonObject match() const { return m_match; }
    /// The server's connection to the site that the game is on: {on, source, game, polling, connected, last_update} (#40, #467).
    QJsonObject ovr() const { return m_ovr; }
    /// That site: "ovr", "profixio" or "genius"; with nothing fed by one, the one used last.
    QString site() const;
    /// Whether there is anything of a game that a new one takes away: one followed, a score, a period or a clock.
    bool gameBegun() const;
    /// Where a lane's song is now, in ms (from its TIME events).
    qint64 position(const QString &addr) const { return posNow(addr); }
    /// How long since the lanes were read, ms: what of a lane's `time` has gone by when it plays (#135).
    qint64 sinceRead() const;
    /// A lane's song is playing (TIME events come for it).
    bool running(const QString &addr) const { return m_pos.value(addr).running; }

    // ---- presses ----
    Q_INVOKABLE void tapPad(const QString &addr);
    /// The made-up waveform of a song that is not measured, `n` heights in percent (#844).
    Q_INVOKABLE QList<int> waveBars(const QString &clip, int n) const { return OvcpRules::waveBars(clip, n); }
    /// A press of a shortcut: all it does, at the same moment. When the lane it shows plays, the press stops what it plays instead,
    /// and starts nothing.
    Q_INVOKABLE void press(const QString &id);
    /// A press now is only the second half of a double tap: less than a second ago the lane was started from this device, and has not
    /// ended, paused or been covered since (#902); or a press of its shortcut stopped it, and
    /// nothing was started there since (#965). When the connection was lost after that
    /// press it counts only if it got through, as the lane tells (#980).
    bool tappedTwice(const QString &addr) const;
    static inline qint64 twiceMs = 1000; // 0 in tests that press faster than anybody
    /// This command is sent from this device: a PLAY starts its lane, and a STOP is a press when it is a shortcut's (`pad`), not Fade out's.
    void pressed(const QString &cmd, bool pad = false);
    /// It was refused: the next press counts.
    void refusedPress(const QString &cmd);
    /// It goes down or up: true when that is what it does (Announce while held, or with a microphone), and `press` is then for the rest.
    Q_INVOKABLE bool hold(const QString &id, bool down);
    /// It is let go of without a press: what held it is gone, or the shortcut is.
    void drop(const QString &id);
    QVariantMap asking() const { return m_asking; }
    /// A press of this lane asks who scored first: it is a team's goal lane, players of the team have songs, and OVR does not tell. A
    /// second press meanwhile plays the team's song at once. False: the press is as any other.
    /// `key`: where the song's mark goes when it is not delivered; empty: the lane's own shortcut.
    bool askScorer(const QString &addr, const QString &key = {});
    /// The answer: that player's song, or the team's (-1).
    Q_INVOKABLE void scorer(int number);
    /// Somebody is answering: there is more time, and then it is this player's, or the team's (-1).
    Q_INVOKABLE void holdAsking(int number = -1);
    /// Nothing is played for it.
    Q_INVOKABLE void dropAsking();
    /// A player's name from the line-up of the game that is followed; it is shown and never saved (RP-50).
    Q_INVOKABLE QString playerName(const QString &side, int number) const;
    Q_INVOKABLE void announcePress();
    /// The microphone (#158): Announce is held then, not tapped. No talker, or not ready: Announce only lowers the music.
    class Talker {
    public:
        virtual ~Talker() = default;
        virtual bool ready() const = 0;
        virtual void hold(bool down) = 0;
    };
    void setTalker(Talker *t) { m_talker = t; }
    bool talkReady() const { return m_talker && m_talker->ready(); }
    /// The microphone is ready, or no longer: Announce says so.
    void talkChanged();
    /// The same as a press on every channel, but down is down and up is up.
    void duckHeld(bool down);
    /// The arena's channels, for a voice to choose from.
    QStringList arenaChannels() const { return m_channels.keys(); }
    /// Announce is held to talk, here or on the deck: false when there is no microphone for it, and the press is an ordinary one.
    Q_INVOKABLE bool talk(bool down);
    /// Who talks to the arena now, a desk's name.
    QString talking() const { return m_talking; }
    /// The deck's Announce key is held down: the music comes back when it is let go, and the screen says so.
    void setAnnounceHeld(bool held) { m_announceHeld = held; }
    Q_INVOKABLE void stopMusic();
    Q_INVOKABLE void stopNow();
    Q_INVOKABLE void pauseResume();
    /// Space (#152): what a press of the playing shortcut does, so it follows the lane's Stop switch; after a stop, the
    /// next Space plays that lane's next song.
    Q_INVOKABLE void space();
    /// The song of `addr` that was stopped and still fades out, else nothing (#266).
    QString leaving(const QString &addr) const;
    QString howOver(const QString &addr) const;
    /// A click on a Game sheet row: strikes it through (MATCH READ for an event, a mark here for a line-up row).
    Q_INVOKABLE void clickRow(const QString &key);
    /// A struck row held 3 s: undone.
    Q_INVOKABLE void undoRow(const QString &key);
    Q_INVOKABLE bool rowRead(const QString &key) const;
    Q_INVOKABLE void selectTab(const QString &tab);
    Q_INVOKABLE void setSheetMode(const QString &mode);
    Q_INVOKABLE void setSheetHeight(int h);
    /// The open sheet's height for a stage this tall in a window this tall.
    Q_INVOKABLE int sheetHeight(int stageH, int windowH) const;
    Q_INVOKABLE void toggleScoreEditor();
    QString warning() const { return m_warning; }
    Q_INVOKABLE void closeWarning();
    Q_INVOKABLE void closeScoreEditor();
    /// The game time by hand from now on (`MATCH GAMETIME OFF`, #191), from what it is: no adapter feeds it.
    Q_INVOKABLE void scoreByHand();
    /// The game clock by hand goes, or stands still (#414).
    Q_INVOKABLE void runClock(bool on);
    /// The game clock by hand is `typed` now, within the period (#687): false, and nothing sent, when it cannot be.
    Q_INVOKABLE bool setClock(const QString &typed);
    Q_INVOKABLE void editScore(const QString &side, int delta);
    /// Plays slot pad n (F1–F8).
    Q_INVOKABLE void tapSlot(int n);

    // ---- the headphones (#90): the arena hears nothing of it ----
    /// What is next on a shortcut; again: silence.
    Q_INVOKABLE void hearPad(const QString &addr);
    /// A lane's plan from song `place` on, from `ms` in it (below 0: from where it starts).
    void hear(const QString &addr, int place, qint64 ms);
    /// A song by itself, from `ms`.
    Q_INVOKABLE void hearSong(const QString &clip, qint64 ms);
    /// How song `place` of a lane follows the one before it.
    Q_INVOKABLE void hearJoin(const QString &addr, int place);
    /// Whether there is anything of that to hear.
    Q_INVOKABLE bool canHearJoin(const QString &addr, int place) const;
    Q_INVOKABLE void stopHearing();
    /// A song from `ms` in the headphones as a jog wheel passes it (#384), for `length` ms, with the level of `lane` when it is
    /// given. Never in the arena: false, and nothing is sent, when nobody has the headphones on. `done` is called with the answer.
    bool hearPiece(const QString &clip, qint64 ms, qint64 length, const QString &lane, std::function<void(const OvcpMessage &)> done);
    /// … and silence; the lanes that are in the headphones too (PFL) stay there.
    void stopPiece();
    bool listening() const { return m_listen || m_listenHeld; }
    Q_INVOKABLE void setListening(bool on);
    /// The same for as long as a key is held; false: there are no headphones.
    bool holdListening(bool down);
    /// A lane in the headphones, before its fader (`MIXER ch-layer PFL`).
    Q_INVOKABLE void setPfl(const QString &addr, bool on);
    /// Every lane of a bus (`MIXER ch PFL`, #322).
    Q_INVOKABLE void setBusPfl(int ch, bool on);
    /// Their level, and how much of the arena is in them, 0 to 1. Sent at most every 50 ms while a slider moves.
    /// A bus's fader, or the master's (`ch` 0), 0 to 1. Sent at most every 50 ms while it moves.
    Q_INVOKABLE void setFader(int ch, double x);
    Q_INVOKABLE void setMute(int ch, bool on);
    QVariantMap mixer() const;
    Q_INVOKABLE void setEarLevel(double x) { setEar("MASTERVOLUME", x); }
    Q_INVOKABLE void setEarBlend(double x) { setEar("BLEND", x); }

    // ---- what moves by the second ----
    /// A playing or paused pad's label: "PLAYING · 1:52".
    Q_INVOKABLE QString leftText(const QString &addr, const QString &label) const;
    /// How far a lane's song is, 0 to 1.
    Q_INVOKABLE double fill(const QString &addr) const;
    /// The crossfade the song in a lane came in with, ms: its cover comes in over the same time.
    Q_INVOKABLE int fadeIn(const QString &addr) const;
    /// What is left of what the lane plays: the song, or the mix it is in.
    std::optional<qint64> left(const QString &addr) const;

    /// Each press's command goes here too (for the tests).
    QStringList sent;

signals:
    void changed();
    void ticked();
    void undeliveredChanged();
    void duckChanged();
    void padTextChanged();
    void standbyModeChanged();
    /// Fade out was pressed: what plays on this computer itself stops too (#404).
    void stopPressed();
    /// Someone else (#453): everyone on the card is asked for.
    void someoneAsked();
    /// A short message for the operator ("Home goal: nothing cued").
    void toast(const QString &text);
    /// A press the server refused: the element shakes red.
    void refused(const QString &key);
    void askingChanged();

private:
    using Then = std::function<void(const OvcpMessage &)>;
    void act(const QString &cmd, const QString &what, const QString &key, Then then = {});
    /// The marks of the stops and of Pause go when the lanes show that the press did arrive, its reply or not (#880).
    void dropLanded();
    void onSubscribed(const QJsonObject &state);
    void onEvent(const QString &name, const QJsonObject &body);
    void applyState(const QJsonObject &st);
    void applyMatch(const QJsonObject &m, bool full);
    void resetMatch();
    void setEvents(const QJsonArray &list);
    void gameChanged();
    void loadLog();
    void loadRoster();
    void loadGames();
    void refresh();
    void rebuild();
    void soon(); // rebuild(), with what the next events tell
    Q_INVOKABLE void onTick();
    void hearAll(const QStringList &cmds, const QString &from);
    void setEar(const QString &prop, double x);
    void sendEar();
    void sendFaders();
    void setChannel(const QString &c, const QString &key, const QJsonValue &v);
    qint64 posNow(const QString &addr) const;
    qint64 lenOf(const QString &addr, const QString &clip) const;
    qint64 gameStart() const;
    QSet<QString> luMarks();
    void luMark(const QString &key, bool read);
    void buildPads();
    void buildCard();
    static QJsonObject cardOf(const QJsonObject &from);
    void heard(const QString &addr);
    void seat();
    void tapLane(const QString &addr, const QString &key);
    void buildSheet();
    void buildNow();
    void buildScore();
    void buildLive();
    void saveSheet();

    void buildMixes();
    QHash<QString, OvcpRules::Mix> m_mix;
    /// A song's name: a streaming track's own, else made from the clip.
    QString titleOf(const QString &clip) const;
    OvcpClient *m_client;
    bool m_up = false, m_wasUp = false;
    QStringList m_padOrder, m_hiddenPads, m_useOrder;
    QList<int> m_buses;
    QSettings m_store;
    KeyedModel m_pads, m_buttons, m_events, m_lineup;
    Shortcuts::List m_shortcuts;
    std::function<QString(int)> m_automations;
    QSet<QString> m_held; // the shortcuts whose Announce is held, each until it is let go of (#873)
    QString m_letGo;      // the one just let go of: the press that comes with it is for the rest of what it does
    enum class Holds { Nothing, Talk, Duck } m_holds = Holds::Nothing; // what they began

    // from the server
    QJsonObject m_channels;
    QJsonObject m_headphones;
    bool m_listen = false, m_listenHeld = false;
    QMap<QString, double> m_earSet;  // what a slider asks for, until the server has it
    QSet<QString> m_earLeft;         // … and is still to be sent
    int m_earAsked = 0;              // answers still to come
    QTimer m_earTimer;
    double m_master = -1;            // the master over all channels; below 0: the server has none
    QMap<int, double> m_faderSet;    // as m_earSet, by channel, 0 the master
    QSet<int> m_faderLeft;
    int m_faderAsked = 0;
    QTimer m_faderTimer;
    QString m_heardFrom;       // the shortcut that is heard
    QStringList m_heardSongs;  // what this desk asked to hear: another desk may have chosen since
    QHash<QString, double> m_duckOverride; // channel → the DUCK level of the last MIXER event (INFO gives it mid-fade)
    struct Pos {
        qint64 pos = 0, at = 0, length = 0;
        bool running = false;
    };
    QHash<QString, Pos> m_pos;
    QHash<QString, qint64> m_from; // a song told of before it begins (`in`): when it does
    /// A song that was stopped and is heard until it has faded out (#266): the shortcut shows it as long.
    struct Leaving {
        QString clip;
        qint64 until = 0;
        double fill = 0;
    };
    QHash<QString, Leaving> m_leaving;
    QJsonObject m_match;
    qint64 m_matchAt = 0;
    QJsonObject m_ovr; // on, game, polling, connected, last_update (the server's OVR connection, #40)
    QStringList m_eventOrder;
    QHash<QString, QJsonObject> m_eventById;
    QHash<QString, int> m_seenAssists;
    QJsonObject m_roster;
    bool m_hasRoster = false;
    qint64 m_rosterAt = 0;
    QJsonArray m_games;
    QString m_gamesFor;
    QJsonObject m_session;
    QString m_lastGame = "\x01"; // never a game id

    // this screen's own
    struct Nd {
        QString id, cmd;
        qint64 at;
        OvcpRules::StopShows shows = OvcpRules::StopShows::Nothing; // of a stop: what its lane shows when it did arrive
    };
    struct Pressed {
        qint64 at;
        bool plays, lost;
    };
    QHash<QString, Pressed> m_pressed; // by lane, what was last started or stopped from here (see tappedTwice)
    QHash<QString, Nd> m_nd;   // a press whose reply did not come within 3 s
    QHash<QString, QString> m_lastPress; // each button's last press, by REQ id: an older one marks nothing
    /// A press of Fade out or Stop now is about what is heard now: the button's older marks go, also of lanes it does not go to (#880).
    void stopPress(const QString &key, const QString &what, const QStringList &cmds);
    QList<Nd> m_resend;        // read marks to send again after a reconnect
    QString musicChannel() const;
    QJsonObject m_points;
    QString m_sport;
    QJsonObject m_show; // what In-game shows, as the engine says it: nothing when all of it
    void setShown(const QJsonObject &show);
    QJsonObject m_transition;
    QJsonObject m_card;
    QVariantMap m_cardView;
    QStringList m_seats; // who is in the entrances, by place
    int m_seatsFor = 0;  // … in this match
    bool m_seatsWait = false; // who came in is newer than the lanes: they are read first
    QJsonObject m_gains;
    QJsonObject m_sponsors;
    QJsonObject m_levels;
    QJsonObject m_reading;  // {"read": n, "of": n} while the server reads the music folder
    QJsonObject m_measured; // {"measured": n, "of": n}, or nothing when the server measures nothing
    int m_duckPct = 20;
    QString m_padText;
    QString m_standbyMode = "ask";
    QHash<QString, qint64> m_autoAt; // "Switch at once": each mute sent, and when (not sent again for 5 s)
    void sendAll(const QStringList &cmds, const QString &what, const QString &key, std::function<void()> done = {});
    QString m_mode = "open", m_tab = "events";
    int m_sheetH = 0; // 0: the default
    int m_badge = 0;
    QSet<QString> m_luRead;
    QString m_luGame = "\x01";
    QVariantMap m_edit;
    int m_editing = 0;

    QVariantMap m_asking;
    QTimer m_askTimer;
    int m_askNumber = -1;

    bool m_announceHeld = false;
    Talker *m_talker = nullptr;
    bool m_holdsTalk = false;
    /// The warning shown, and the last one that was closed (the server's state keeps it).
    QString m_warning, m_warningIs, m_warned;
    QString m_talking;
    QVariantMap m_now, m_score, m_announce, m_sound, m_sheet;
    QString m_live;
    int m_tick = 0;
    qint64 m_readAt = 0;
    QTimer m_ticker, m_refresh, m_rosterTimer, m_soon;
    QElapsedTimer m_clock;
    qint64 m_soonAt = 0, m_free = 0, m_rest = 20; // by m_clock: when the next one is due, when it may be, and the rest between two
    QString m_spaceLane; // the lane Space stopped last: the next Space plays its next song (#152), and it alone says CUED (#238)
};
