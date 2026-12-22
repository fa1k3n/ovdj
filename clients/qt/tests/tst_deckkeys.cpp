// The Stream Deck's keys (SD-02, SD-03, SD-06, SD-10, SD-13 to SD-18): the layout, every key's commands and faces
// from an RCP state, the lane checks. Ported from the Rust deck crate's tests (keys.rs, face.rs, rcp.rs) with #81.
#include "deckkeys.h"
#include "deckrender.h"

#include <QDir>

#include <QJsonArray>
#include <QJsonDocument>
#include <QTest>

using namespace Deck;

namespace {

QJsonObject lane(const QString &name) {
    return QJsonObject{{"name", name}, {"resume", false}, {"auto", false}, {"mix", 0}, {"volume", 1.0}, {"foreground", QJsonValue()},
                       {"suspended", QJsonValue()}, {"background", QJsonValue()}, {"waiting", QJsonArray()}, {"played", QJsonArray()},
                       {"starts", QJsonObject()}};
}

/// The lanes of `setup standard` (no PAD, COLOR or ICON), with a cue on Home goal and two sound-effect pads (PAD ON),
/// one with its horn.
struct Fixture {
    QJsonObject ch1, ch2, match, session;

    Fixture() {
        QJsonObject home = lane("Home goal");
        home["background"] = QJsonObject{{"clip", "goals/rock-the-rink"}, {"seek", 0}, {"length", 95000}, {"hot", true}};
        QJsonObject horn = lane("Air horn");
        horn["played"] = QJsonArray{QJsonObject{{"clip", "sfx/air-horn"}}};
        horn["pad"] = true;
        QJsonObject siren = lane("Siren");
        siren["pad"] = true;
        ch1 = {{"10", lane("Intermission")}, {"20", lane("Break music")}, {"30", lane("Power play")},
               {"40", lane("Penalty")}, {"50", lane("Away goal")}, {"60", home}};
        ch2 = {{"10", lane("Crowd SFX")}, {"20", horn}, {"30", siren}};
        match = QJsonObject{{"ovr", false}, {"connected", false}, {"score", QJsonObject{{"home", 2}, {"away", 1}}}, {"period", 2},
                            {"clock", "27:00"}, {"home", QJsonObject{{"name", "Testby HC"}, {"code", "TBY"}}}, {"away", QJsonValue()}};
        session = {{"name", "Final 3"}, {"modified", false}};
    }
    void set(int ch, const QString &layer, const QString &key, const QJsonValue &v) {
        QJsonObject &c = ch == 1 ? ch1 : ch2;
        QJsonObject l = c.value(layer).toObject();
        l[key] = v;
        c[layer] = l;
    }
    QJsonObject channels(double duck1 = 1.0, double duck2 = 1.0) const {
        return {{"1", QJsonObject{{"mastervolume", 1.0}, {"duck", duck1}, {"layers", ch1}}},
                {"2", QJsonObject{{"mastervolume", 1.0}, {"duck", duck2}, {"layers", ch2}}}};
    }
    State state(double duck1 = 1.0, double duck2 = 1.0) const { return State::from(channels(duck1, duck2), match, session); }
};

QJsonObject song(const QString &clip, qint64 pos, qint64 len, bool paused = false) {
    return {{"clip", clip}, {"position", pos}, {"length", len}, {"paused", paused}};
}

std::optional<Action> now(const QStringList &c) { return Action{false, c}; }
std::optional<Action> hold(const QString &c) { return Action{true, {c}}; }

} // namespace

class TestDeckKeys : public QObject {
    Q_OBJECT
private slots:
    void mmssRoundsUp() {
        QCOMPARE(mmss(80), QString("1:20"));
        QCOMPARE(mmss(79.2), QString("1:20"));
        QCOMPARE(mmss(0), QString("0:00"));
        QCOMPARE(mmss(-3), QString("0:00"));
        QCOMPARE(mmss(1200), QString("20:00"));
    }

    /// SD-17: a lane's colour and icon are taken only when they are what RCP allows.
    void laneColoursAndIconsAreChecked() {
        QCOMPARE(color("#4A7BD0").value_or(""), QString("#4a7bd0"));
        for (const char *bad : {"red", "#abc", "#12345g", "4a7bd0", "#4a7bd0ff", "url(#x)"})
            QVERIFY2(!color(bad), bad);
        QCOMPARE(icon("horn").value_or(""), QString("horn"));
        QCOMPARE(icon("M4 4h16v16H4z").value_or(""), QString("M4 4h16v16H4z"));
        QCOMPARE(icon("m12 3 2.7 5.6-1e1,2Z").value_or(""), QString("m12 3 2.7 5.6-1e1,2Z"));
        for (const char *bad : {"", "M", "goal", "Horn", "<script>", "M4 4\"/><script>", "M4 4h16 url(x)", "4 4h16", "M1 1 &amp;"})
            QVERIFY2(!icon(bad), bad);
        QVERIFY2(!icon("M" + QString("1 ").repeated(1500)), "too long");
    }

    void blankIsNothingShown() {
        QVERIFY(Face{}.blank());
        Face f;
        f.big = "2–1";
        QVERIFY(!f.blank());
    }

    /// SD-03, SD-13, SD-18: slot lanes in the top row (by channel, the highest layer first), the sound-effect pads
    /// (PAD ON) in the bottom row.
    void lanesGoOnThePadsByRole() {
        const State s = Fixture().state();
        const QStringList p = pads(s);
        QCOMPARE(p.mid(0, 8), QStringList({"1-60", "1-50", "1-40", "1-30", "1-20", "1-10", "2-10", ""}));
        QCOMPARE(p.mid(More, 3), QStringList({"2-20", "2-30", ""}));
        const QList<Face> k = faces({&s});
        QCOMPARE(k[0].label, QString("Home goal"));
        QCOMPARE(k[0].sub, QString("Cued · Rock The Rink"));
        QCOMPARE(k[0].icon, QString("goal"));
        QCOMPARE(k[0].color, QString("home"));
        QVERIFY2(k[1].gray && k[1].sub == "Nothing cued", "an empty lane is gray");
        QCOMPARE(k[6].label, QString("Crowd SFX"));
        QCOMPARE(k[6].icon, QString("puck"));
        QCOMPARE(k[More].label, QString("Air horn"));
        QVERIFY2(!k[More].gray, "a sound-effect pad with a sound");
        QVERIFY(k[More + 1].gray && k[More + 1].sub == "No sound set");
        QVERIFY(k[7].blank() && k[More + 2].blank());
    }

    /// SD-21: the keys follow the app's order and leave its hidden pads out.
    void theKeysFollowTheAppsOrder() {
        State s = Fixture().state();
        s.shown = QStringList({"1-20", "1-60", "2-30", "2-20"});
        const QStringList p = pads(s);
        QCOMPARE(p.mid(0, 8), QStringList({"1-20", "1-60", "", "", "", "", "", ""}));
        QCOMPARE(p.mid(More, 3), QStringList({"2-30", "2-20", ""}));
    }

    /// SD-22, SD-23: each deck size has a standard layout; a layout of the editor puts any function on any key; "pad"
    /// keys take the lanes, "sfx" keys those that did not fit and then the sound-effect pads; a layout that is not
    /// one (wrong length, a function not known) is the standard one.
    void everyDeckSizeHasItsLayout() {
        QCOMPARE(model("mini").keys(), 6);
        QCOMPARE(model("pedal").px, 0);
        QCOMPARE(model("nope").id, QString("xl"));
        for (const Model &m : models())
            QCOMPARE(standard(m.id).size(), m.keys());
        Fixture f;
        State s = f.state();
        View mini{&s, true, 20, false, standard("mini")};
        const QList<Face> k = faces(mini);
        QCOMPARE(k.size(), 6);
        QCOMPARE(k[0].label, QString("Home goal"));
        QCOMPARE(k[2].label, QString("Penalty"));
        QCOMPARE(k[3].label, QString("Stop music"));
        QCOMPARE(k[4].label, QString("Announce"));
        QCOMPARE(action(mini, 0), now({"PLAY 1-60"}));
        QVERIFY(action(mini, 4)->commands.first().startsWith("MIXER 1 DUCK"));
        QCOMPARE(action(mini, 6), std::nullopt);
        // the 15 keys: 5 lane pads, then the lanes left over and the sound-effect pads on the bottom row
        const QStringList p = pads(s, standard("mk2"));
        QCOMPARE(p.mid(0, 5), (QStringList{"1-60", "1-50", "1-40", "1-30", "1-20"}));
        QCOMPARE(p.mid(10, 5), (QStringList{"1-10", "2-10", "2-20", "2-30", ""}));
        // the editor's: Announce first, a pad, the score
        View mine{&s, true, 20, false, {"announce", "pad", "score", "", "stop-now", "home-up"}};
        const QList<Face> m = faces(mine);
        QCOMPARE(m[0].label, QString("Announce"));
        QCOMPARE(m[1].label, QString("Home goal"));
        QCOMPARE(m[2].big, QString("2–1"));
        QVERIFY(m[3].blank());
        QCOMPARE(action(mine, 5)->hold, true);
        QCOMPARE(mine.fn(0), QString("announce"));
        QCOMPARE(layout("mini", {"announce", "pad"}), standard("mini"));
        QCOMPARE(layout("mini", {"pad", "pad", "pad", "pad", "pad", "fly"}), standard("mini"));
        QCOMPARE(layout("mini", mine.keys), mine.keys);
    }

    /// SD-13, SD-18: a tap plays a lane; on a playing one it stops it with a fade; a sound-effect pad plays its one
    /// sound by name, ALONGSIDE.
    void padsSendWhatTheWebScreenSends() {
        Fixture f;
        State s = f.state();
        View v{&s};
        QCOMPARE(action(v, 0), now({"PLAY 1-60"}));
        QCOMPARE(action(v, 1), std::nullopt);
        QCOMPARE(action(v, More), now({"PLAY 2-20 sfx/air-horn ALONGSIDE"}));
        QCOMPARE(action(v, More + 1), std::nullopt);

        f.set(1, "60", "foreground", song("goals/rock-the-rink", 5000, 95000));
        f.set(1, "20", "suspended", song("pause/organ", 1000, 60000));
        f.set(2, "10", "background", QJsonObject{{"clip", "sfx/make-some-noise"}, {"seek", 0}, {"length", 4000}});
        f.set(2, "20", "foreground", song("sfx/air-horn", 0, 3000));
        s = f.state();
        v = {&s};
        QCOMPARE(action(v, 0), now({"STOP 1-60 MIX 800"}));
        QCOMPARE(action(v, 4), now({"PLAY 1-20"}));  // a covered lane plays again
        QCOMPARE(action(v, 6), now({"PLAY 2-10"}));  // a lane without PAD is a slot, whatever its channel
        QCOMPARE(action(v, More), now({"STOP 2-20 MIX 800"}));
    }

    /// SD-13: Stop music and Stop now go lane by lane, the lowest layer first; Announce ducks every channel and brings
    /// them back; Pause and Resume say what they do.
    void stopAnnounceAndPause() {
        Fixture f;
        State s = f.state();
        View v{&s};
        QCOMPARE(action(v, StopMusic), std::nullopt);
        QCOMPARE(action(v, Pause), std::nullopt);
        QCOMPARE(action(v, Announce), now({"MIXER 1 DUCK 0.20 300", "MIXER 2 DUCK 0.20 300"}));
        QList<Face> k = faces(v);
        QVERIFY(k[StopMusic].gray && k[StopNow].gray && k[Pause].gray);
        QCOMPARE(k[Announce].sub, QString("Music to 20%"));

        f.set(1, "60", "foreground", song("goals/rock-the-rink", 5000, 95000));
        f.set(1, "20", "suspended", song("pause/organ", 1000, 60000));
        f.set(2, "10", "foreground", song("sfx/noise", 0, 4000));
        s = f.state(0.2, 0.2);
        v = {&s};
        QCOMPARE(action(v, StopMusic), now({"STOP 1-20 MIX 800", "STOP 1-60 MIX 800", "STOP 2-10 MIX 800"}));
        QCOMPARE(action(v, StopNow), now({"STOP 1-20 MIX 0", "STOP 1-60 MIX 0", "STOP 2-10 MIX 0"}));
        QCOMPARE(action(v, Pause), now({"PAUSE 1-60"}));
        QCOMPARE(action(v, Announce), now({"MIXER 1 DUCK 1.0 800", "MIXER 2 DUCK 1.0 800"}));
        k = faces(v);
        QVERIFY(k[Announce].lit);
        QCOMPARE(k[Announce].label, QString("Announcing"));
        QCOMPARE(k[Announce].color, QString("danger"));
        QCOMPARE(k[Announce].sub, QString("Music at 20%"));

        f.set(1, "60", "foreground", song("goals/rock-the-rink", 5000, 95000, true));
        f.set(2, "10", "foreground", QJsonValue());
        s = f.state();
        v = {&s};
        QCOMPARE(action(v, Pause), now({"RESUME 1-60"}));
        QCOMPARE(faces(v)[Pause].label, QString("Resume"));
    }

    /// SD-14: a pad shows its lane's state: cued, playing with the time left (and lit), covered, paused; now playing.
    void padFacesFollowTheLanes() {
        Fixture f;
        f.set(1, "60", "foreground", song("goals/rock-the-rink", 5000, 95000));
        f.set(1, "20", "suspended", song("pause/organ", 1000, 60000));
        State s = f.state();
        QList<Face> k = faces({&s});
        QVERIFY(k[0].lit);
        QCOMPARE(k[0].sub, QString("1:30 left"));
        QCOMPARE(k[4].sub, QString("Covered"));
        QVERIFY(!k[4].lit);
        QCOMPARE(k[NowLane].label, QString("Home goal"));
        QCOMPARE(k[NowTitle].label, QString("Rock The Rink"));
        QCOMPARE(k[NowLeft].big, QString("1:30"));
        // where the song is now comes from the In-game view (its TIME events), not from the state
        s.position = [](const QString &addr) { return addr == "1-60" ? 15000 : 0; };
        QCOMPARE(faces({&s})[0].sub, QString("1:20 left"));
        s.position = [](const QString &) { return 60000; };
        QCOMPARE(faces({&s})[NowLeft].big, QString("0:35"));
    }

    /// SD-17: a lane key takes the lane's own colour and icon when the server has usable ones, else picks both by
    /// the lane's name.
    void laneKeysTakeTheLanesColourAndIcon() {
        Fixture f;
        f.set(1, "60", "color", "#F0A050");
        f.set(1, "60", "icon", "puck");
        f.set(1, "50", "icon", "M4 4h16v16H4z");
        f.set(1, "40", "color", "red");
        f.set(1, "40", "icon", "<script>alert(1)</script>");
        f.set(1, "30", "icon", "rocket");
        f.set(2, "20", "color", "#f0c94a");
        f.set(2, "20", "icon", "horn");
        State s = f.state();
        QList<Face> k = faces({&s});
        QCOMPARE(qMakePair(k[0].icon, k[0].color), qMakePair(QString("puck"), QString("#f0a050")));
        QCOMPARE(qMakePair(k[1].icon, k[1].color), qMakePair(QString("M4 4h16v16H4z"), QString("away")));
        QCOMPARE(qMakePair(k[2].icon, k[2].color), qMakePair(QString("whistle"), QString("pen")));
        QCOMPARE(k[3].icon, QString("pp"));
        QCOMPARE(qMakePair(k[More].icon, k[More].color), qMakePair(QString("horn"), QString("#f0c94a")));
        QCOMPARE(qMakePair(k[5].icon, k[5].color), qMakePair(QString("zamboni"), QString("ok")));

        f.set(1, "60", "foreground", song("goals/rock-the-rink", 0, 95000));
        s = f.state();
        k = faces({&s});
        QCOMPARE(qMakePair(k[NowLane].icon, k[NowLane].color), qMakePair(QString("puck"), QString("#f0a050")));
        QCOMPARE(k[NowLeft].color, QString("#f0a050"));
    }

    /// SD-17, SD-18: the keys follow the lanes: a new look, a lane that became a sound-effect pad, a look taken off.
    void keysFollowLaneChanges() {
        Fixture f;
        f.set(1, "60", "color", "#aa3311");
        f.set(1, "60", "icon", "trophy");
        f.set(2, "10", "pad", true);
        f.set(2, "10", "background", QJsonObject{{"clip", "sfx/make-some-noise"}, {"seek", 0}, {"length", 4000}});
        State s = f.state();
        QList<Face> k = faces({&s});
        QCOMPARE(qMakePair(k[0].icon, k[0].color), qMakePair(QString("trophy"), QString("#aa3311")));
        QVERIFY2(k[6].blank(), "Crowd SFX left the top row");
        QCOMPARE(pads(s)[More], QString("2-10"));
        QCOMPARE(k[More].label, QString("Crowd SFX"));
        QCOMPARE(action({&s}, More), now({"PLAY 2-10 sfx/make-some-noise ALONGSIDE"}));
        QCOMPARE(k[More].sub, QString("0:04"));

        s = Fixture().state();
        k = faces({&s});
        QCOMPARE(qMakePair(k[0].icon, k[0].color), qMakePair(QString("goal"), QString("home")));
        QCOMPARE(k[6].label, QString("Crowd SFX"));
    }

    /// SD-15: the score keys and New game need the hold; while OVR is connected the score is OVR's.
    void scoreAndNewGameNeedAHold() {
        Fixture f;
        State s = f.state();
        View v{&s};
        QCOMPARE(action(v, HomeUp), hold("MATCH SET HOME 3"));
        QCOMPARE(action(v, HomeDown), hold("MATCH SET HOME 1"));
        QCOMPARE(action(v, AwayUp), hold("MATCH SET AWAY 2"));
        QCOMPARE(action(v, AwayDown), hold("MATCH SET AWAY 0"));
        QCOMPARE(action(v, NewGame), hold("SESSION RESTART"));
        QCOMPARE(action(v, Period), now({"MATCH SET PERIOD 3"}));
        QCOMPARE(action(v, Score), std::nullopt);
        QCOMPARE(action(v, Clock), std::nullopt);
        QList<Face> k = faces(v);
        QCOMPARE(k[Score].label, QString("TBY · Away"));
        QCOMPARE(k[Score].big, QString("2–1"));
        QCOMPARE(k[Clock].big, QString("7:00"));
        QCOMPARE(k[Period].big, QString("P2"));
        QVERIFY(k[HomeUp].hold && k[NewGame].hold);

        f.match["score"] = QJsonObject{{"home", 0}, {"away", 1}};
        f.match["period"] = "OT";
        f.match["clock"] = "61:30";
        f.session = {{"name", QJsonValue()}, {"modified", true}};
        s = f.state();
        v = {&s};
        QCOMPARE(action(v, HomeDown), std::nullopt);  // not below 0
        QVERIFY(faces(v)[HomeDown].gray);
        QCOMPARE(action(v, Period), std::nullopt);  // overtime is the last
        QCOMPARE(action(v, NewGame), hold("SESSION RESTART"));
        QCOMPARE(faces(v)[Clock].big, QString("1:30"));

        f.match["connected"] = true;
        s = f.state();
        v = {&s};
        // The score by hand always works, also while OVR feeds the game time (#191); the clock key says where it is from.
        QCOMPARE(action(v, HomeUp), hold("MATCH SET HOME 1"));
        QCOMPARE(faces(v)[HomeUp].sub, QString("Hold 2 s"));
        QCOMPARE(faces(v)[Clock].sub, QString("From OVR"));
        f.match["gametime"] = QJsonObject{{"adapter", QJsonValue()}, {"state", QJsonValue()}};
        s = f.state();
        v = {&s};
        QCOMPARE(action(v, HomeUp), hold("MATCH SET HOME 1"));
        QCOMPARE(faces(v)[Clock].sub, QString());
    }

    /// SD-02, SD-10, SD-11: every key that presses maps to an action and only those; without the server nothing acts.
    void pressFlagsMatchTheActions() {
        Fixture f;
        for (bool playing : {false, true}) {
            if (playing)
                f.set(1, "60", "foreground", song("goals/rock-the-rink", 5000, 95000));
            const State s = f.state();
            const View v{&s};
            const QList<Face> k = faces(v);
            for (int key = 0; key < Keys; ++key) {
                const auto a = action(v, key);
                QVERIFY2(a.has_value() == (k[key].press && !k[key].gray), qPrintable(QString("key %1").arg(key)));
                QVERIFY2((a && a->hold) == k[key].hold, qPrintable(QString("key %1: hold").arg(key)));
            }
        }
        const State s = f.state();
        const View off{&s, false};
        const QList<Face> k = faces(off);
        for (int key = 0; key < Keys; ++key)
            QVERIFY(!action(off, key) && !k[key].press);
        QCOMPARE(k[NowLane].sub, QString("Not connected"));
    }

    /// With PUCKSPIN_DECK_PNG=DIR, writes every key in every skin to DIR, to look at.
    void writePngsWhenAsked() {
        const QString dir = qEnvironmentVariable("PUCKSPIN_DECK_PNG");
        if (dir.isEmpty())
            QSKIP("PUCKSPIN_DECK_PNG is not set");
        QDir().mkpath(dir);
        Fixture f;
        f.set(1, "60", "foreground", song("goals/rock-the-rink", 5000, 95000));
        f.set(1, "20", "suspended", song("pause/organ", 1000, 60000));
        // the look of the standard game type, and a path icon
        const QList<std::array<const char *, 3>> looks{{"10", "#4ad07a", "loop"}, {"20", "#a99cf0", "pause"}, {"30", "#f0c94a", "bolt"},
                                                        {"40", "#e58bb7", "whistle"}, {"50", "#5fe0d4", "net"}};
        for (const auto &[l, c, i] : looks) {
            f.set(1, l, "color", c);
            f.set(1, l, "icon", i);
        }
        f.set(2, "10", "icon", "crowd");
        f.set(2, "20", "icon", "horn");
        f.set(2, "30", "icon", "M12 3l8 16H4z");
        f.set(2, "30", "color", "#2a3a80");
        const State s = f.state();
        const QList<Face> k = faces({&s});
        for (const QString &skin : Skins)
            for (int i = 0; i < k.size(); ++i)
                QVERIFY(image(k[i], skin).save(QString("%1/%2-%3.png").arg(dir, skin).arg(i, 2, 10, QChar('0'))));
    }
};

QTEST_MAIN(TestDeckKeys)
#include "tst_deckkeys.moc"
