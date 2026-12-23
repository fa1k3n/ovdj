// The RCP In-game screen's operator rules (DC-24 to DC-30), the cases of the web screen's clients/rcp-web/dev/test.mjs.
#include "rcprules.h"

#include <QJsonObject>
#include <QDateTime>
#include <QJsonArray>
#include <QDateTime>
#include <QJsonDocument>
#include <QTest>

using namespace RcpRules;

static QJsonObject J(const char *json) { return QJsonDocument::fromJson(json).object(); }

class TestRcpRules : public QObject {
    Q_OBJECT
private slots:
    void stopAndAnnounceActOnEveryChannel() {
        const QJsonObject idle = J(R"({"1":{"duck":1},"2":{"duck":1}})");
        QVERIFY(stopCommands(idle).isEmpty());
        const QJsonObject playing = J(R"({"1":{"duck":1,"layers":{
            "10":{"foreground":null,"suspended":null,"background":{"clip":"i"}},
            "20":{"foreground":null,"suspended":{"clip":"x","paused":false}},
            "60":{"foreground":{"clip":"x","paused":false},"suspended":null},
            "100":{"foreground":{"clip":"x","paused":true},"suspended":null}}},
          "2":{"duck":1,"layers":{"10":{"foreground":{"clip":"x"}},"20":{"foreground":{"clip":"x","alongside":true}}}}})");
        QCOMPARE(stoppableLanes(playing), QStringList({"1-20", "1-60", "1-100", "2-10", "2-20"}));
        QCOMPARE(stopCommands(playing), QStringList({"STOP 1-20 MIX 800", "STOP 1-60 MIX 800", "STOP 1-100 MIX 800", "STOP 2-10 MIX 800", "STOP 2-20 MIX 800"}));
        QCOMPARE(stopNowCommands(playing).first(), "STOP 1-20 MIX 0");
        QCOMPARE(stopOrder({"STOP 1-60 MIX 800", "STOP 1-20 MIX 800", "STOP 1-60 MIX 800"}), QStringList({"STOP 1-20 MIX 800", "STOP 1-60 MIX 800"}));
        QVERIFY(!anyDucked(idle));
        QCOMPARE(announceCommands(idle, 20), QStringList({"MIXER 1 DUCK 0.20 300", "MIXER 2 DUCK 0.20 300"}));
        const QJsonObject ducked = J(R"({"1":{"duck":1},"2":{"duck":0.2}})");
        QVERIFY(anyDucked(ducked));
        QCOMPARE(announceCommands(ducked, 20), QStringList({"MIXER 1 DUCK 1.0 800", "MIXER 2 DUCK 1.0 800"}));
    }

    /// DC-97: which lane goes over to another at a press of Hand over, and what is said of how.
    void whatHandsOver() {
        const auto channels = [](const char *home, const char *rest = R"("background":{"clip":"b"})", const char *away = "{}") {
            return J(qPrintable(QString(R"({"1":{"layers":{"20":{"name":"Break music",%2},"50":%3,"60":%1}}})").arg(home, rest, away)));
        };
        const char *beat = R"({"name":"Home goal","foreground":{"clip":"a"},"then":{"lane":"1-20","beat":8},"match":"ON"})";
        HandOver h = handsOver(channels(beat));
        QVERIFY(h.can && h.beat && h.onBeat);
        QCOMPARE(h.addr, "1-60");
        QCOMPARE(h.to, "1-20");
        QCOMPARE(h.name, "Break music");
        QCOMPARE(h.says, "To Break music, on the beat");
        const auto says = [&](const char *then) {
            const HandOver x = handsOver(channels(qPrintable(QString(R"({"name":"Home goal","foreground":{"clip":"a"},%1})").arg(then))));
            return x.onBeat ? "BEAT " + x.says : x.says;
        };
        // an ordinary crossfade, and why
        QCOMPARE(says(R"("then":{"lane":"1-20","beat":8},"match":"TEMPO")"), "To Break music, a crossfade: tempos too far apart");
        QCOMPARE(says(R"("then":{"lane":"1-20","beat":8},"match":"NO BEATS")"), "To Break music, a crossfade: no beats known");
        QCOMPARE(says(R"("then":{"lane":"1-20","beat":8},"match":"SPOTIFY")"), "To Break music, a crossfade: from Spotify");
        QCOMPARE(says(R"("then":{"lane":"1-20","beat":8})"), "To Break music, on the beat if the songs fit");
        QCOMPARE(says(R"("then":{"lane":"1-20","mix":4000})"), "To Break music, a crossfade");
        QCOMPARE(says(R"("then":{"lane":"1-20","mix":0})"), "To Break music, at once");
        // gray, and why
        QVERIFY(!handsOver({}).can);
        QCOMPARE(handsOver({}).says, "Nothing plays");
        QCOMPARE(says(R"("then":null)"), "No hand-over set");
        h = handsOver(channels(beat, R"("background":null)"));
        QVERIFY(!h.can);
        QCOMPARE(h.says, "Break music has no song to play");
        QVERIFY(!handsOver(channels(beat, R"("background":{"clip":"b","missing":true})")).can);
        QVERIFY(handsOver(channels(beat, R"("background":null,"suspended":{"clip":"b"})")).can);
        QVERIFY(!handsOver(channels(R"({"foreground":{"clip":"a","paused":true},"then":{"lane":"1-20","mix":0}})")).can);
        QVERIFY(!handsOver(channels(R"({"foreground":{"clip":"a","preview":true},"then":{"lane":"1-20","mix":0}})")).can);
        QVERIFY(!handsOver(channels(R"({"background":{"clip":"a"},"then":{"lane":"1-20","mix":0}})")).can);
        // in the pause before a song that starts by itself it can too
        QVERIFY(handsOver(channels(R"({"delay":500,"then":{"lane":"1-20","mix":0}})")).can);
        // the one on top; one below it only when that has none
        QCOMPARE(handsOver(channels(beat, R"("background":{"clip":"b"})", R"({"foreground":{"clip":"c","alongside":true},"then":{"lane":"1-20","mix":0}})")).addr, "1-60");
        QCOMPARE(handsOver(channels(R"({"foreground":{"clip":"a"}})", R"("background":{"clip":"b"})", R"({"foreground":{"clip":"c"},"then":{"lane":"1-20","mix":0}})")).addr, "1-50");
    }

    /// DC-86: what the headphones play for a lane's plan is what a press would play, on their own lane.
    void hearingAPlan() {
        const QJsonObject lane = J(R"({"auto":false,"mix":0,"starts":{"b":5000},"ends":{"b":65000},
            "background":{"clip":"a b","place":1,"seek":10000,"end":40000,"fade":2000},
            "waiting":[{"clip":"b","place":2,"auto":true,"mix":4000},{"clip":"c","place":3,"auto":true,"delay":1500},
                       {"clip":"spotify:track:x","place":4,"auto":true,"delay":500},{"clip":"d","place":5}]})");
        QCOMPARE(hearCommands("PFL", lane, 1, -1),
                 QStringList({"CLEAR PFL", "LOADBG PFL \"a b\" SEEK 10000 LENGTH 30000 FADE 2000", "LOADBG PFL b SEEK 5000 LENGTH 60000 AUTO MIX 4000",
                              "LOADBG PFL c SEEK 0 AUTO DELAY 1500", "PLAY PFL"})); // and no further: Spotify plays one song at a time
        QCOMPARE(hearCommands("PFL", lane, 1, 25000)[1], "LOADBG PFL \"a b\" SEEK 25000 LENGTH 15000 FADE 2000");
        QCOMPARE(hearCommands("PFL", lane, 4, -1), QStringList({"PLAY PFL spotify:track:x SEEK 0"}));
        QCOMPARE(hearCommands("PFL", lane, 5, -1), QStringList({"CLEAR PFL", "LOADBG PFL d SEEK 0", "PLAY PFL"}));
        QVERIFY(hearCommands("PFL", lane, 6, -1).isEmpty() && hearCommands("PFL", lane, 0, -1).isEmpty() && hearCommands("", lane, 1, -1).isEmpty());

        const auto length = [](const QString &c) { return c == "b" ? 70000 : c == "c" ? 9000 : 0; };
        QCOMPARE(hearJoinCommands("PFL", lane, 2, length), QStringList({"CLEAR PFL", "LOADBG PFL \"a b\" SEEK 30000 LENGTH 10000 FADE 2000",
                                                                        "LOADBG PFL b SEEK 5000 LENGTH 12000 AUTO MIX 4000", "PLAY PFL"}));
        // no longer than the song is
        QCOMPARE(hearJoinCommands("PFL", lane, 3, length), QStringList({"CLEAR PFL", "LOADBG PFL b SEEK 59000 LENGTH 6000",
                                                                        "LOADBG PFL c SEEK 0 LENGTH 8000 AUTO DELAY 1500", "PLAY PFL"}));
        QVERIFY(hearJoinCommands("PFL", lane, 4, length).isEmpty()); // Spotify's
        QVERIFY(hearJoinCommands("PFL", lane, 5, length).isEmpty()); // waits for a press
        QVERIFY(hearJoinCommands("PFL", lane, 1, length).isEmpty());
        // a lane that plays on by itself goes on past the mix, with its own crossfade, and with LOOP round to the songs before (#227)
        QJsonObject by = J(R"({"auto":true,"mix":3000,"background":{"clip":"b","place":1},"waiting":[{"clip":"c","place":2},
            {"clip":"gone","place":3,"missing":true},{"clip":"d","place":4,"auto":true,"mix":500}]})");
        QCOMPARE(hearCommands("PFL", by, 2, -1), QStringList({"CLEAR PFL", "LOADBG PFL c SEEK 0", "LOADBG PFL d SEEK 0 AUTO MIX 500", "PLAY PFL"}));
        by["loop"] = true;
        QCOMPARE(hearCommands("PFL", by, 2, -1), QStringList({"CLEAR PFL", "LOADBG PFL c SEEK 0", "LOADBG PFL d SEEK 0 AUTO MIX 500", "LOADBG PFL b SEEK 0 AUTO MIX 3000", "PLAY PFL"}));
        by["auto"] = false; // each song waits for a press
        QCOMPARE(hearCommands("PFL", by, 1, -1), QStringList({"CLEAR PFL", "LOADBG PFL b SEEK 0", "PLAY PFL"}));
        QJsonArray many;
        for (int i = 2; i < 60; ++i)
            many << QJsonObject{{"clip", "c"}, {"place", i}};
        by["auto"] = true;
        by["waiting"] = many;
        QCOMPARE(hearCommands("PFL", by, 1, -1).size(), 14); // twelve songs, CLEAR and PLAY
        // its own crossfade at a transition
        const QJsonObject on = J(R"({"auto":true,"mix":3000,"background":{"clip":"b","place":1},"waiting":[{"clip":"c","place":2}]})");
        QCOMPARE(hearJoinCommands("PFL", on, 2, length), QStringList({"CLEAR PFL", "LOADBG PFL b SEEK 61000 LENGTH 9000", "LOADBG PFL c SEEK 0 LENGTH 9000 AUTO MIX 3000", "PLAY PFL"}));
        // one that goes over to another shortcut does so after its mix: no more is heard, and there is no such transition (#220)
        QJsonObject over = by, joined = on;
        over["then"] = joined["then"] = J(R"({"lane":"1-60","mix":4000})");
        QCOMPARE(hearCommands("PFL", over, 1, -1), QStringList({"CLEAR PFL", "LOADBG PFL b SEEK 0", "PLAY PFL"}));
        QVERIFY(hearJoinCommands("PFL", joined, 2, length).isEmpty());
    }

    void padTaps() {
        QCOMPARE(padCommand("playing", "2-10"), "STOP 2-10 MIX 800");
        for (const char *st : {"suspended", "cued", "empty"})
            QCOMPARE(padCommand(st, "1-60"), "PLAY 1-60");
        // a sound-effect lane (PAD ON, #49) plays ALONGSIDE, on any channel; the channel says nothing (#65)
        QCOMPARE(padCommand("cued", "2-10"), "PLAY 2-10");
        QCOMPARE(padCommand("cued", "1-70", J(R"({"pad":true})")), "PLAY 1-70 ALONGSIDE");
        QCOMPARE(alongside(J(R"({"name":"Crowd SFX"})")), "");
        QCOMPARE(alongside(J(R"({"pad":true})")), " ALONGSIDE");
        QVERIFY(resendsItself("MATCH READ \"3152-penalty-HAM\"") && resendsItself("MATCH UNREAD x"));
        for (const char *c : {"PLAY 1-60", "STOP 1-60 MIX 0", "PAUSE 1-20", "MIXER 1 DUCK 0.20 300", "MATCH SET HOME 2", "SESSION NEW"})
            QVERIFY2(!resendsItself(c), c);
    }

    void presets() {
        QVERIFY(isPreset(J(R"({"pad":true})")));
        QVERIFY(!isPreset(J(R"({"pad":false})")) && !isPreset(J(R"({"name":"Goal horn"})")) && !isPreset({}));
        // where a new sound effect goes: the sound effects' channel, 10 above its highest lane, at least 20
        QCOMPARE(nextPresetAddr(J(R"({"1":{"layers":{"60":{}}},"2":{"layers":{"10":{},"30":{"pad":true}}}})")), "2-40");
        QCOMPARE(nextPresetAddr(J(R"({"1":{"layers":{"60":{}}},"3":{"layers":{}}})")), "3-20");
        QCOMPARE(nextPresetAddr({}), "");
        QCOMPARE(presetCommand(J(R"({"background":{"clip":"sfx/goal-horn"},"played":[]})"), "2-20"), "PLAY 2-20 sfx/goal-horn ALONGSIDE");
        QCOMPARE(presetCommand(J(R"({"background":null,"played":[{"clip":"sfx/air horn"},{"clip":"sfx/a"}]})"), "2-30"), "PLAY 2-30 \"sfx/air horn\" ALONGSIDE");
        QCOMPARE(presetCommand(J(R"({"foreground":{"clip":"sfx/a","paused":false},"background":{"clip":"sfx/a"}})"), "2-20"), "STOP 2-20 MIX 800");
        QCOMPARE(presetCommand(J(R"({"background":null,"played":[]})"), "2-20"), "");
        QCOMPARE(presetClip({}), "");
    }

    void padLayoutRows() {
        PadLayout L = padLayout(300, 984, 2, 6);
        QCOMPARE(L.show, false);
        QCOMPARE(L.slotH, 300);
        L = padLayout(2 * 130 + 12 + 12 + 54, 984, 2, 6);
        QVERIFY(L.show);
        QCOMPARE(L.slotH, 272);
        QCOMPARE(L.across, 6);
        QVERIFY(!padLayout(2 * 130 + 12 + 12 + 53, 984, 2, 6).show);
        L = padLayout(1000, 1448, 2, 9);
        QVERIFY(L.show);
        QCOMPARE(L.slotH, 2 * 245 + 12);
        QCOMPARE(L.across, 9);
        QCOMPARE(padLayout(1000, 500, 2, 3).across, 4);
        QVERIFY(!padLayout(1000, 984, 2, 0).show);
        QCOMPARE(sheetDefaultHeight(816), 300);
        QCOMPARE(sheetDefaultHeight(768), 254);
    }

    void lineups() {
        const auto P = [](int n, const char *pos, QJsonValue line) {
            return QJsonObject{{"number", n}, {"first", "A"}, {"last", QString("B%1").arg(n)}, {"position", pos}, {"line", line}};
        };
        const QJsonObject team{{"players", QJsonArray{P(5, "D", 1), P(19, "F", 1), P(30, "G", QJsonValue()), P(14, "F", 2), P(1, "G", QJsonValue()), P(8, "F", 1)}},
                               {"coaches", QJsonArray{QJsonObject{{"role", "Head coach"}, {"name", "Tränarsson, Kalle"}}}}};
        const auto order = readoutOrder(team);
        QStringList labels;
        for (const auto &g : order)
            labels << g.label;
        QCOMPARE(labels, QStringList({"GOALIES", "LINE 1", "LINE 2", "COACHES"}));
        QCOMPARE(order[0].rows[0].number, "30");
        QCOMPARE(order[0].rows[1].number, "1");
        QCOMPARE(order[1].rows[0].number, "19");
        QCOMPARE(order[1].rows[1].number, "8");
        QCOMPARE(order[1].rows[2].number, "5");
        QCOMPARE(order[1].rows[0].key, "#19");
        QCOMPARE(order[3].rows[0].key, "c0");
        QCOMPARE(order[3].rows[0].name, "Kalle Tränarsson");
        QCOMPARE(order[3].rows[0].pos, "Head coach");
        QVERIFY(readoutOrder({}).isEmpty());
        QCOMPARE(personName("Domarsson, Anna"), "Anna Domarsson");
        QCOMPARE(personName("Anna Domarsson"), "Anna Domarsson");
        const qint64 now = QDateTime(QDate(2026, 12, 20), QTime(18, 22)).toMSecsSinceEpoch();
        const qint64 start = startOf("18:30", now);
        QCOMPARE(start - now, 8 * 60000);
        QCOMPARE(startOf("", now), -1);
        QCOMPARE(lineupState({}, start, now), "missing");
        QCOMPARE(lineupState(QJsonObject{{"players", QJsonArray()}}, startOf("18:40", now), now), "pending");
        QCOMPARE(lineupState({}, -1, now), "pending");
        QCOMPARE(lineupState(QJsonObject{{"players", QJsonArray{P(1, "G", QJsonValue())}}}, start, now), "ready");
    }

    void look() {
        // the same numbers as the web screen, so a song looks the same there
        QCOMPARE(hash("goals/a"), 2315708579u);
        QCOMPARE(hash("Påhittad"), 3141277308u);
        QCOMPARE(title("goals/rock-the-rink"), "Rock The Rink");
        QCOMPARE(title("pause/breathe_instrumental.mp3"), "Breathe Instrumental");
        QCOMPARE(title("arena/Blur - Song 2.flac"), "Blur – Song 2");
        QCOMPARE(title("spotify:track:x"), "Spotify Track");
        QCOMPARE(mmss(112000), "1:52");
        QCOMPARE(clockInPeriod("27:13", 2), "7:13");
        QCOMPARE(clockInPeriod("12:00", 1), "12:00");
        // by the game's format (#289): 3 × 15, and an overtime after 2 × 20
        const QJsonObject youth{{"periods", 3}, {"length", "15:00"}, {"intermission", "10:00"}, {"overtime", "none"}, {"shootout", false}};
        const QJsonObject f14{{"periods", 2}, {"length", "20:00"}, {"intermission", "15:00"}, {"overtime", "05:00"}, {"shootout", true}};
        QCOMPARE(clockInPeriod("17:13", 2, youth), "2:13");
        QCOMPARE(clockInPeriod("41:10", "OT", f14), "1:10");
        QCOMPARE(formatSays(gameFormat(youth)), "3 periods of 15 min. Intermission 10 min.");
        QCOMPARE(formatSays(gameFormat(f14)), "2 periods of 20 min, then overtime of 5 min and a shootout. Intermission 15 min.");
        QCOMPARE(nextPeriod(2, gameFormat(f14)), 3);
        QCOMPARE(nextPeriod("OT", gameFormat(f14)), 0);
        QCOMPARE(nextPeriod(3, gameFormat(youth)), 0);
        QCOMPARE(nextPeriod(0, gameFormat({})), 1);
        QCOMPARE(nextPeriod(3, gameFormat({})), 4);
        QCOMPARE(clockInPeriod("", 1), "––:––");
        QCOMPARE(slotIcon("Away goal").first, "net");
        QCOMPARE(slotIcon("Home goal").first, "puck");
        QCOMPARE(presetIcon("Air horn"), qMakePair(QString("horn"), QString("yellow")));
        // a lane's state on its pad
        QCOMPARE(laneView(J(R"({"foreground":{"clip":"a","paused":false}})")).st, "playing");
        QCOMPARE(laneView(J(R"({"foreground":{"clip":"a","paused":true}})")).label, "Paused");
        QCOMPARE(laneView(J(R"({"suspended":{"clip":"a"}})")).label, "Covered");
        QCOMPARE(laneView(J(R"({"background":{"clip":"b"}})")).clip, "b");
        QCOMPARE(laneView(J(R"({"waiting":[{"clip":"w"}]})")).st, "cued");
        QCOMPARE(laneView({}).st, "empty");
        // songs whose files are gone (#217): what a press plays, or that none is left
        LaneView v = laneView(J(R"({"background":{"clip":"a","missing":true},"waiting":[{"clip":"b","missing":true},{"clip":"c"}]})"));
        QCOMPARE(v.st + " " + v.clip + " " + v.label, "cued c Skips 2 missing");
        QVERIFY(v.gone);
        v = laneView(J(R"({"background":{"clip":"a","missing":true},"waiting":[{"clip":"b","missing":true}]})"));
        QCOMPARE(v.st + " " + v.clip + " " + v.label, "cued a Missing");
        QVERIFY(!laneView(J(R"({"background":{"clip":"a"},"waiting":[{"clip":"b","missing":true}]})")).gone);
        QVERIFY(played(J(R"({"played":[{"clip":"b"}]})"), "b"));
    }
    void whenSomethingCameIsShort() { // DC-59
        const QDateTime now(QDate(2026, 12, 21), QTime(13, 0));
        QCOMPARE(since(now.addSecs(-12), now), "12 s ago");
        QCOMPARE(since(now.addSecs(-300), now), "5 min ago");
        QCOMPARE(since(now.addSecs(-7200), now), "11:00");
        QCOMPARE(since(QDateTime(QDate(2026, 12, 20), QTime(20, 32)), now), "Sun 20:32");
        QCOMPARE(since(QDateTime(QDate(2026, 12, 1), QTime(20, 32)), now), "1 Dec");
        QCOMPARE(since(now.addSecs(5), now), "0 s ago");
    }
    void aMixIsOne() { // DC-58
        const auto lane = [](const char *json) { return QJsonDocument::fromJson(json).object(); };
        const auto length = [](const QString &) { return qint64(100000); };
        const QJsonObject l = lane(R"({"foreground":{"clip":"b","position":21000,"length":30000,"seek":20000,"end":30000,"auto":true,"mix":0},
          "played":[{"clip":"a","seek":0,"end":10000},{"clip":"x","auto":true}],
          "background":{"clip":"a","seek":40000,"end":60000,"auto":true,"mix":4000,"fade":5000},"waiting":[{"clip":"c","seek":0}]})");
        const Mix m = mixOf(l, length);
        QCOMPARE(m.parts.size(), 3); // not the mix before it, nor the next press
        QCOMPARE(m.now, 1);
        QCOMPARE(QList<qint64>({m.parts[0].at, m.parts[1].at, m.parts[2].at, m.length}), QList<qint64>({0, 10000, 16000, 36000}));
        QCOMPARE(m.position(21000), 11000);
        QCOMPARE(m.parts[2].fade, 4000);
        // a song alone is whole, with its place in it
        const Mix one = mixOf(lane(R"({"foreground":{"clip":"a","position":15000,"length":100000},"played":[{"clip":"b"}],"waiting":[],"starts":{"a":10000}})"), length);
        QCOMPARE(one.parts.size(), 1);
        QCOMPARE(one.position(15000), 15000);
        QVERIFY(mixOf(lane(R"({"foreground":null})"), length).parts.isEmpty());
    }
    // DC-34 the standby output (#60), as the web screen's RW-25 cases
    void standbyOutput() {
        const auto chs = [](const char *a, bool am, const char *b, bool bm) {
            const QString one = QString(R"J({"outputs":[{"output":1,"name":"Scarlett 2i2 USB","state":"%1","muted":%2,"error":"gone"},)J"
                                        R"J({"output":2,"name":"System default (Built-in Audio)","state":"%3","muted":%4,"error":null}]})J")
                                    .arg(a, am ? "true" : "false", b, bm ? "true" : "false");
            return QJsonDocument::fromJson(QString("{\"1\":%1,\"2\":%1}").arg(one).toUtf8()).object();
        };
        StandbyPlan p = standbyPlan(chs("ok", false, "ok", true));
        QVERIFY(!p.lost.any && !p.standby.any);
        QVERIFY(!standbyPlan(J(R"({"1":{"output":{"state":"lost"}}})")).lost.any); // a server before #58
        p = standbyPlan(chs("lost", false, "ok", true));
        QVERIFY(p.lost.any);
        QCOMPARE(p.lost.from, "Scarlett 2i2 USB");
        QCOMPARE(p.lost.to, "System default (Built-in Audio)");
        QCOMPARE(p.lost.cmds, QStringList({"MIXER 1 OUTPUT 2 MUTE OFF", "MIXER 1 OUTPUT 1 MUTE ON", "MIXER 2 OUTPUT 2 MUTE OFF", "MIXER 2 OUTPUT 1 MUTE ON"}));
        for (const char *st : {"missing", "lost", "off"}) {
            p = standbyPlan(chs("lost", false, st, true));
            QVERIFY(p.lost.any);
            QVERIFY2(p.lost.to.isEmpty() && p.lost.cmds.isEmpty(), st);
        }
        p = standbyPlan(chs("lost", true, "ok", false));
        QVERIFY(!p.lost.any && p.standby.any && !p.standby.back && p.standby.cmds.isEmpty());
        QCOMPARE(p.standby.mainState, "lost");
        p = standbyPlan(chs("ok", true, "ok", false));
        QVERIFY(!p.lost.any && p.standby.back);
        QCOMPARE(p.standby.cmds, QStringList({"MIXER 1 OUTPUT 1 MUTE OFF", "MIXER 1 OUTPUT 2 MUTE ON", "MIXER 2 OUTPUT 1 MUTE OFF", "MIXER 2 OUTPUT 2 MUTE ON"}));
        QVERIFY(resendsItself("MIXER 1 OUTPUT 2 MUTE OFF"));
        QVERIFY(!resendsItself("MIXER 1 DUCK 0.20 300"));
    }

    void theLanesLook() {
        // the lane's own colour and icon (#49), else picked by its name
        QCOMPARE(lookOf(J(R"({"name":"Away goal"})")), qMakePair(QString("net"), QString("acc")));
        const QJsonObject own{{"name", "Away goal"}, {"color", "\x23" "4a7bd0"}, {"icon", "star"}};
        QCOMPARE(lookOf(own), qMakePair(QString("star"), own.value("color").toString()));
        QCOMPARE(lookOf(J(R"({"name":"Goal horn","pad":true})")), qMakePair(QString("horn"), QString("home")));
        QCOMPARE(lookOf(J(R"({"name":"Medals","icon":"M4 4h16v16H4z"})")).first, "M4 4h16v16H4z");
    }

    void aLanesSongsInPlayOrder() {
        const QJsonObject lane = J(R"({"played":[{"clip":"b"},{"clip":"a"}],"foreground":{"clip":"c","paused":false},
            "background":{"clip":"d"},"waiting":[{"clip":"e","seek":0},{"clip":"f","missing":true}]})");
        const QList<LaneSong> s = laneSongs(lane);
        QStringList got;
        for (const LaneSong &x : s)
            got << QString("%1 %2 %3").arg(x.clip, x.st).arg(x.entry);
        QCOMPARE(got, QStringList({"a x 0", "b x 0", "c p 0", "d n 1", "e w 2", "f w 3"}));
        QVERIFY(s.last().missing);
        // a covered song counts as the one playing; with no cue the first waiting one is entry 1
        const QList<LaneSong> t = laneSongs(J(R"({"suspended":{"clip":"c"},"waiting":[{"clip":"e"}]})"));
        QCOMPARE(t.size(), 2);
        QCOMPARE(t[0].st, "p");
        QCOMPARE(t[1].entry, 1);
        QVERIFY(laneSongs({}).isEmpty());
        QVERIFY(previewClip(J(R"({"foreground":{"clip":"c"}})")).isEmpty());
    }

    // Requirements: DC-60. What one press plays: a song and those joined to it.
    void aLanesMixes() {
        const auto say = [](const char *json) {
            QStringList got;
            for (const LaneMix &m : laneMixes(laneSongs(J(json))))
                got << QString("%1 %2+%3 e%4+%5").arg(m.st).arg(m.first).arg(m.size).arg(m.entry).arg(m.count);
            return got;
        };
        // nothing plays: a played mix, then the next one of three songs, then a song alone
        QCOMPARE(say(R"({"played":[{"clip":"b","auto":true},{"clip":"a"}],"background":{"clip":"c"},
            "waiting":[{"clip":"d","auto":true},{"clip":"e","auto":true},{"clip":"f"}]})"),
                 QStringList({"x 0+2 e0+0", "n 2+3 e1+3", "w 5+1 e4+1"}));
        // in the middle of a mix: what it has played and what is left are one, and the one after it is next
        const char *mid = R"({"played":[{"clip":"a"},{"clip":"z"}],"foreground":{"clip":"b","auto":true},
            "background":{"clip":"c","auto":true},"waiting":[{"clip":"d"},{"clip":"e"}]})";
        QCOMPARE(say(mid), QStringList({"x 0+1 e0+0", "p 1+3 e1+1", "n 4+1 e2+1", "w 5+1 e3+1"}));
        // in the pause between two of its songs a mix is still one, and the next one
        QCOMPARE(say(R"({"played":[{"clip":"a"}],"background":{"clip":"b","auto":true}})"), QStringList({"n 0+2 e1+1"}));
    }
    // Requirements: DC-60. The plan's order, not the one a shuffled pad plays in.
    void aPlanKeepsItsOrder() {
        const QJsonObject lane = J(R"({"played":[{"clip":"d","place":3},{"clip":"a","place":0}],"foreground":{"clip":"b","place":1},
            "background":{"clip":"e","place":4},"waiting":[{"clip":"c","place":2}]})");
        QStringList got;
        for (const LaneSong &x : laneSongs(lane))
            got << QString("%1 %2 %3 %4").arg(x.place).arg(x.clip, x.st).arg(x.entry);
        QCOMPARE(got, QStringList({"1 a x 0", "2 b p 0", "3 c w 2", "4 d x 0", "5 e n 1"}));
        // one played by its name has no place: after the one before it
        const QJsonObject named = J(R"({"played":[{"clip":"a","place":4}],"foreground":{"clip":"z"},"background":{"clip":"e","place":7}})");
        QCOMPARE(laneSongs(named)[1].clip, "z");
    }
    // Requirements: DC-62. One song is moved out of its mix, or into one.
    void oneSongMovesAlone() {
        const QJsonArray l = planOf(J(R"({"background":{"clip":"a"},"waiting":[{"clip":"b","auto":true,"mix":2000},{"clip":"c","auto":true,"mix":0},{"clip":"d"}]})"));
        QCOMPARE(l.size(), 4);
        const auto mv = [&](int n, int at, bool joined) { return moveAlone("1-60", l, n, "1-60", l, at, joined); };
        // the first one out, to the end: the song after it is the first now
        QCOMPARE(mv(1, 5, false), QStringList({"MOVE 1-60 PLAN 1 4", "LOADBG 1-60 b PLAN 1 REPLACE"}));
        // the middle one out: the ones left are cut together (c was already); a mix of its own
        QCOMPARE(mv(2, 5, false), QStringList({"MOVE 1-60 PLAN 2 4", "LOADBG 1-60 b PLAN 4 REPLACE"}));
        // the last of the mix becomes a mix where it is
        QCOMPARE(mv(3, 4, false), QStringList({"LOADBG 1-60 c PLAN 3 REPLACE"}));
        // a song alone into the mix, after its first
        QCOMPARE(mv(4, 2, true), QStringList({"MOVE 1-60 PLAN 4 2", "LOADBG 1-60 d AUTO PLAN 2 REPLACE"}));
        // the crossfade goes with the song it brought in
        QCOMPARE(mv(1, 3, true), QStringList({"MOVE 1-60 PLAN 1 2", "LOADBG 1-60 b PLAN 1 REPLACE", "LOADBG 1-60 a AUTO PLAN 2 REPLACE"}));
        QVERIFY(mv(2, 2, true).isEmpty()); // where it is
        QVERIFY(mv(2, 3, true).isEmpty());
        QVERIFY(mv(4, 5, false).isEmpty());
        QVERIFY(mv(9, 1, false).isEmpty());
        // to another pad: never joined to nothing
        QCOMPARE(moveAlone("1-60", l, 1, "1-50", {}, 1, true), QStringList({"MOVE 1-60 PLAN 1 1 TO 1-50", "LOADBG 1-60 b PLAN 1 REPLACE"}));
        const QJsonArray s = planOf(J(R"({"background":{"clip":"spotify:track:x"},"waiting":[{"clip":"b","auto":true},{"clip":"spotify:track:y","auto":true,"mix":1000}]})"));
        // two Spotify songs left beside each other: a pause
        QCOMPARE(moveAlone("1-60", s, 2, "1-50", {}, 1, false),
                 QStringList({"MOVE 1-60 PLAN 2 1 TO 1-50", "LOADBG 1-60 spotify:track:y AUTO DELAY 500 PLAN 2 REPLACE", "LOADBG 1-50 b PLAN 1 REPLACE"}));
    }
    void howASongFollows() {
        const QJsonObject e = J(R"({"clip":"b","seek":1000,"end":9000,"fade":4000})"), a = J(R"({"clip":"a"})");
        const auto say = [&](const char *kind, int ms) { return loadEdited("1-60", joinedBy(e, kind, ms, a), 2); };
        QCOMPARE(say("cut", 0), "LOADBG 1-60 b SEEK 1000 LENGTH 8000 AUTO FADE 4000 PLAN 2 REPLACE");
        QCOMPARE(say("mix", 2500), "LOADBG 1-60 b SEEK 1000 LENGTH 8000 AUTO MIX 2500 FADE 4000 PLAN 2 REPLACE");
        QCOMPARE(say("delay", 1500), "LOADBG 1-60 b SEEK 1000 LENGTH 8000 AUTO DELAY 1500 FADE 4000 PLAN 2 REPLACE");
        QCOMPARE(loadEdited("1-60", joinedBy(joinedBy(e, "mix", 2500, a), "end", 0, a), 2), "LOADBG 1-60 b SEEK 1000 LENGTH 8000 FADE 4000 PLAN 2 REPLACE");
    }
    void aPlayedSongIsLoadedAsItWas() {
        QCOMPARE(loadAgain("1-20", J(R"({"clip":"a b","seek":500})"), 1), "LOADBG 1-20 \"a b\" PLAN 1");
        QCOMPARE(loadAgain("1-20", J(R"({"clip":"a","seek":39500,"end":55500,"auto":true,"mix":4000,"fade":4000})"), 3),
                 "LOADBG 1-20 a SEEK 39500 LENGTH 16000 AUTO MIX 4000 FADE 4000 PLAN 3");
        QCOMPARE(loadAgain("1-20", J(R"({"clip":"a","auto":true,"mix":0,"delay":500})"), 2), "LOADBG 1-20 a AUTO DELAY 500 PLAN 2");
    }

    // Requirements: DC-50. A preview is not one of the lane's songs: the previewed cue is shown once, not also as
    // playing; a song the preview covers is still the one playing.
    void aPreviewIsNoSongOfTheLane() {
        const QJsonObject lane = J(R"({"foreground":{"clip":"g","preview":true},"background":{"clip":"g"},"played":[{"clip":"a"}]})");
        QStringList got;
        for (const LaneSong &x : laneSongs(lane))
            got << QString("%1 %2 %3").arg(x.clip, x.st).arg(x.entry);
        QCOMPARE(got, QStringList({"a x 0", "g n 1"}));
        QCOMPARE(previewClip(lane), "g");
        const QJsonObject covering = J(R"({"foreground":{"clip":"r","preview":true},"suspended":{"clip":"b"},"background":{"clip":"c"}})");
        QCOMPARE(laneSongs(covering).first().clip, "b");
        QCOMPARE(laneSongs(covering).first().st, "p");
    }

    // Requirements: DC-44
    void nudgingAnEnd() {
        QCOMPARE(endNudged(180000, -500, 0, 180000), 179500); // from the song's end: an end point
        QCOMPARE(endNudged(179500, 500, 0, 180000), 180000);  // back at the end: none
        QCOMPARE(endNudged(180000, 500, 0, 180000), 180000);
        QCOMPARE(endNudged(31000, -500, 30000, 180000), 31000); // a second after the start at least
        QCOMPARE(endNudged(60000, 500, 0, 0), 60500);           // no length known: no upper bound
    }

    // Requirements: DC-46
    void teamsByHand() {
        QCOMPARE(teamsCommand(" Testby HC ", "TBY", "Provstads IF", ""), R"(MATCH SET HOMENAME "Testby HC" HOMECODE TBY AWAYNAME "Provstads IF")");
        QCOMPARE(teamsCommand("", "", "Norrby", "nor"), R"(MATCH SET HOMENAME "" AWAYNAME Norrby AWAYCODE nor)");
    }

    void nudgingAStart() {
        QCOMPARE(nudged(0, -500, 180000), 0);
        QCOMPARE(nudged(1000, 500, 180000), 1500);
        QCOMPARE(nudged(179000, 500, 180000), 179000);
        QCOMPARE(nudged(5000, 500, 0), 5500); // no length known: no upper bound
    }

    void setupNotes() {
        QCOMPARE(setupNote({}, false), "");
        QCOMPARE(setupNote({}, true), "No channels set up — see default.toml on the server");
        QCOMPARE(setupNote(J(R"({"1":{"layers":{}}})"), true), "No shortcuts set up yet");
        QCOMPARE(setupNote(J(R"({"1":{"layers":{"60":{}}}})"), true), "");
    }

    void gameTypes() {
        const QJsonObject file = J(R"({"name":"F10","lanes":[{"lane":"1-10","name":"Warm-up","icon":"loop"},
            {"lane":"1-20","name":"Match music"},{"lane":"2-20","name":"Signal","pad":true}]})");
        const QJsonObject plan = J(R"({"name":"F10 poolspel","description":"Pool play","added":[{"lane":"2-20","name":"Signal"}],
            "replaced":[{"lane":"1-10","name":"Warm-up","was":"Intermission"},{"lane":"1-20","name":"Match music","was":"Match music"}],
            "removed":[{"lane":"1-60","name":"Home goal"}],"missing":[{"lane":"1-10","clip":"warmup/anthem"},{"lane":"1-10","clip":"venue:x1","title":"Gone Song"}],"playing":[]})");
        const GameTypePreview p = gameTypePreview(file, plan);
        QCOMPARE(p.name, "F10 poolspel");
        QCOMPARE(p.description, "Pool play");
        QCOMPARE(p.after.size(), 3);
        QVERIFY(p.after[2].value("pad").toBool());
        QCOMPARE(p.gone, QStringList({"1-60", "1-10"}));
        QCOMPARE(p.missing, QStringList({"Warm-up: warmup/anthem", "Warm-up: Gone Song"}));
        QVERIFY(!p.mustStop);
        QVERIFY(gameTypePreview(file, J(R"({"playing":["1-20"]})")).mustStop);
        QCOMPARE(gameTypeFile("F14 - Göta"), "F14 - Göta.json");
        QCOMPARE(gameTypeFile("  "), "My game type.json");
        // never out of the folder, never hidden
        QCOMPARE(gameTypeFile("../../F12: a/b"), "F12 a b.json");
        QCOMPARE(gameTypeFile(".."), "My game type.json");
        // a new pad covers the others: over the highest lane of the channel with the most pads
        QCOMPARE(nextPadAddr(J(R"({"1":{"layers":{"10":{},"60":{}}},"2":{"layers":{"20":{"pad":true},"30":{"pad":true},"40":{"pad":true}}}})")), "1-70");
        QCOMPARE(nextPadAddr(J(R"({"1":{"layers":{}}})")), "1-10");
        QCOMPARE(nextPadAddr({}), "");
        QCOMPARE(refusalReason("403 GAMETYPE ERROR stop the music first: 1-20 is playing"), "stop the music first: 1-20 is playing");
        QCOMPARE(refusalReason("404 SESSION ERROR"), "");
    }
};

QTEST_GUILESS_MAIN(TestRcpRules)
#include "tst_rcprules.moc"
