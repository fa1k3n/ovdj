// The OVCP In-game screen's operator rules (DC-24 to DC-30), the cases of the web screen's clients/ovcp-web/dev/test.mjs.
#include "ovcprules.h"

#include <QJsonObject>
#include <QDateTime>
#include <QJsonArray>
#include <QDateTime>
#include <QJsonDocument>
#include <QRandomGenerator>
#include <QTest>

using namespace OvcpRules;

static QJsonObject J(const char *json) { return QJsonDocument::fromJson(json).object(); }

class TestOvcpRules : public QObject {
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
        QVERIFY(sounds(playing) && !sounds(idle)); // DC-193
        QVERIFY(!sounds(J(R"({"1":{"layers":{"60":{"foreground":{"clip":"goals/a","paused":true}}}}})")));
        QVERIFY(stopNowCommands(idle).isEmpty());
        QCOMPARE(stopNowCommands(J(R"({"1":{"layers":{}},"2":{"layers":{"20":{"foreground":null},"10":{"foreground":null}}}})")), QStringList({"STOP 2-10 MIX 0"})); // what still fades (#280)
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

    /// DC-178 (#529): how the songs of a lane that mixes on the beat will meet, from what the server says of its list.
    void howTheSongsOfALaneMeet() {
        QJsonObject lane = J(R"({"auto":true,"mix":{"beat":16,"length":4000},"joins":["ON","TEMPO",null],"foreground":{"clip":"a","place":1},
            "background":{"clip":"b","place":2},"waiting":[{"clip":"c","place":3},{"clip":"d","place":4,"auto":true}]})");
        QCOMPARE(laneMix(lane), 4000);
        QCOMPARE(laneBeats(lane), 16);
        const auto meets = [&] {
            QStringList all;
            for (const LaneSong &s : laneSongs(lane))
                all << s.meets;
            return all;
        };
        QCOMPARE(meets(), QStringList({"", "ON", "TEMPO", ""}));
        // in any order: only of the one that is next
        lane["shuffle"] = true;
        QCOMPARE(meets(), QStringList({"", "ON", "", ""}));
        QCOMPARE(meetWords("TEMPO"), "a crossfade: tempos too far apart");
        // as before, without
        lane["mix"] = 3000;
        lane.remove("joins");
        QCOMPARE(laneMix(lane), 3000);
        QCOMPARE(laneBeats(lane), 0);
        QCOMPARE(meets(), QStringList({"", "", "", ""}));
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

        // on the beat in the arena (#529): in the headphones the crossfade that stands in for it
        QJsonObject beat = lane;
        beat["auto"] = true;
        beat["mix"] = QJsonObject{{"beat", 8}, {"length", 2500}};
        QCOMPARE(hearCommands("PFL", beat, 5, -1), QStringList({"CLEAR PFL", "LOADBG PFL d SEEK 0", "PLAY PFL"}));
        beat["loop"] = true;
        QCOMPARE(hearCommands("PFL", beat, 5, -1)[2], "LOADBG PFL \"a b\" SEEK 10000 LENGTH 30000 AUTO MIX 2500 FADE 2000");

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
        // pressed again, a stop is a new press (#880); a song, a goal or an automation is the same one
        for (const QString c : {"STOP 1-60 MIX 0", "PAUSE 1-20", "RESUME 1-20", "MIXER 1 DUCK 0.20 300"})
            QVERIFY2(sentAnew(c), qPrintable(c));
        for (const QString c : {"PLAY 1-60", "AUTOMATION RUN 1", "MATCH SET HOME 2", "MIXER 1 OUTPUT 2 MUTE OFF", "TRANSITION CUT"})
            QVERIFY2(!sentAnew(c), qPrintable(c));
        const auto landed = [](const char *lane) { return stopLanded(QJsonDocument::fromJson(lane).object()); };
        QVERIFY(landed("{}") && landed(R"({"foreground":null,"suspended":null,"background":{"clip":"a"}})"));
        QVERIFY(!landed(R"({"foreground":{"paused":false}})") && !landed(R"({"suspended":{}})") && !landed(R"({"delay":2})") && !landed(R"({"started":true})"));
        QVERIFY(!landed(R"({"foreground":{"paused":true}})"));
        QVERIFY(landed(R"({"hold":true,"foreground":{"paused":true}})") && !landed(R"({"hold":true,"foreground":{"paused":false}})"));
        QVERIFY(resendsItself("MATCH READ \"3152-penalty-HAM\"") && resendsItself("MATCH UNREAD x"));
        for (const char *c : {"PLAY 1-60", "STOP 1-60 MIX 0", "PAUSE 1-20", "MIXER 1 DUCK 0.20 300", "MATCH SET HOME 2", "SESSION NEW"})
            QVERIFY2(!resendsItself(c), c);
    }

    // #264: the channels are the groups, and where a lane goes in one.
    void groupsOfLanes() {
        const QJsonObject c = J(R"({"1":{"name":"Music","layers":{"10":{},"20":{},"25":{}}},"2":{"layers":{}},"10":{"name":"Speech"}})");
        const QList<Group> all = groups(c);
        QCOMPARE(all.size(), 3);
        QCOMPARE(all[0].name, "Music");
        QVERIFY(all[1].ch == 2 && all[1].name == "Bus 2");
        // as the server calls one without a name of its own (#314)
        QCOMPARE(groups({{"3", QJsonObject{{"name", "Channel 3"}}}})[0].name, "Bus 3");
        QVERIFY(all[2].ch == 10 && all[2].name == "Speech");
        QCOMPARE(newLane(c, 1), "1-35");
        QCOMPARE(newLane(c, 2), "2-10");
        QCOMPARE(newLane(c, 3), "");
        QCOMPARE(laneBetween(c, 1, "1-20", "1-10"), "1-15");
        QCOMPARE(laneBetween(c, 1, "", "1-25"), "1-35"); // on top
        QCOMPARE(laneBetween(c, 1, "1-10", ""), "1-5");  // below them all
        QCOMPARE(laneBetween(J(R"({"1":{"layers":{"10":{},"11":{}}}})"), 1, "1-11", "1-10"), "1-21"); // no place between
        QCOMPARE(laneBetween(c, 2, "", ""), "2-10");
    }

    void theSheetsHeight() {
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
        QCOMPARE(waveBars("spotify:track:x", 8), (QList<int>{27, 50, 47, 42, 46, 27, 30, 72}));
        QCOMPARE(title("goals/rock-the-rink"), "Rock The Rink");
        QCOMPARE(title("pause/breathe_instrumental.mp3"), "Breathe Instrumental");
        QCOMPARE(title("arena/Blur - Song 2.flac"), "Blur – Song 2");
        QCOMPARE(title("spotify:track:x"), "Spotify Song");
        QCOMPARE(mmss(112000), "1:52");
        QCOMPARE(clockInPeriod("27:13", 2), "7:13");
        QCOMPARE(clockInPeriod("12:00", 1), "12:00");
        // by the game's format (#289): 3 × 15, and an overtime after 2 × 20
        const QJsonObject youth{{"periods", 3}, {"length", "15:00"}, {"intermission", "10:00"}, {"overtime", "none"}, {"shootout", false}};
        const QJsonObject f14{{"periods", 2}, {"length", "20:00"}, {"intermission", "15:00"}, {"overtime", "05:00"}, {"shootout", true}};
        QCOMPARE(clockInPeriod("17:13", 2, youth), "2:13");
        QCOMPARE(clockInPeriod("41:10", "OT", f14), "1:10");
        // the clock by hand (#687), written within the period and sent as the total time
        const QJsonObject handball{{"periods", 2}, {"length", "30:00"}, {"overtime", "none"}}, open{{"periods", 2}, {"length", "20:00"}, {"overtime", "open"}};
        QCOMPARE(clockCommand("28:55", 1, handball), "MATCH SET CLOCK 28:55");
        // the site's periods are shorter than the format's (#870)
        const QJsonObject second{{"from", "25:00"}, {"length", "25:00"}};
        QCOMPARE(clockInPeriod("28:00", 2, handball, second), "3:00");
        QCOMPARE(clockInPeriod("30:00", 2, handball, second), "5:00");
        QCOMPARE(periodLength(2, handball, second), 1500);
        QCOMPARE(clockCommand("3:00", 2, handball, second), "MATCH SET CLOCK 28:00");
        QCOMPARE(clockCommand("25:01", 2, handball, second), "");
        QCOMPARE(clockCommand("8:55", 2, handball), "MATCH SET CLOCK 38:55");
        QCOMPARE(clockCommand("855", 2, handball), "MATCH SET CLOCK 38:55");
        QCOMPARE(clockCommand(" 30.00 ", 2, handball), "MATCH SET CLOCK 60:00");
        QCOMPARE(clockCommand("30:01", 1, handball), "");
        QCOMPARE(clockCommand("5:00", 0, handball), "MATCH SET PERIOD 1 CLOCK 05:00");
        QCOMPARE(clockCommand("5:00", QJsonValue::Null), "MATCH SET PERIOD 1 CLOCK 05:00");
        QCOMPARE(clockCommand("19:55", 2), "MATCH SET CLOCK 39:55");
        QCOMPARE(clockCommand("1:10", "OT", f14), "MATCH SET CLOCK 41:10");
        QCOMPARE(clockCommand("5:01", "OT", f14), "");
        QCOMPARE(clockCommand("25:00", "OT", open), "MATCH SET CLOCK 65:00");
        for (const char *bad : {"1:75", "12", "", "x"})
            QCOMPARE(clockCommand(bad, 1, f14), "");
        QCOMPARE(formatSays(gameFormat(youth)), "3 periods of 15 min. Intermission 10 min.");
        QCOMPARE(formatSays(gameFormat(f14)), "2 periods of 20 min, then overtime of 5 min and a shootout. Intermission 15 min.");
        // named by its shape, with the break in a tooltip (#620)
        const QJsonObject u13{{"periods", 3}, {"length", "15:00"}, {"intermission", "15:00"}, {"first_intermission", "04:00"}, {"overtime", "none"}, {"shootout", false}};
        QCOMPARE(formatSays(gameFormat(u13)), "3 periods of 15 min. First intermission 4 min, then 15 min.");
        QCOMPARE(formatBreak(gameFormat(u13)), "First break 4 min, then 15 min");
        QCOMPARE(formatBreak(gameFormat(f14)), "15 min break");
        QCOMPARE(formatBreak(gameFormat({{"periods", 1}, {"length", "40:00"}, {"intermission", "15:00"}})), "No break");
        const QJsonObject u12{{"periods", 2}, {"length", "08:00"}, {"intermission", "02:00"}, {"running_clock", true}, {"overtime", "none"}, {"shootout", false}};
        QCOMPARE(formatBreak(gameFormat(u12)), "2 min break, running clock");
        QCOMPARE(formatSays(gameFormat(u12)), "2 periods of 8 min. Intermission 2 min. Running clock.");
        QCOMPARE(formatLabel("2×20", gameFormat(f14)), "2×20");
        QCOMPARE(formatLabel("2 x 20", gameFormat(f14)), "2×20");
        QCOMPARE(formatLabel("U12 cup", gameFormat(f14)), "U12 cup 2×20");
        QCOMPARE(nextPeriod(2, gameFormat(f14)), 3);
        QCOMPARE(nextPeriod("OT", gameFormat(f14)), 0);
        QCOMPARE(nextPeriod(3, gameFormat(youth)), 0);
        QCOMPARE(nextPeriod(0, gameFormat({})), 1);
        QCOMPARE(nextPeriod(3, gameFormat({})), 4);
        QCOMPARE(clockInPeriod("", 1), "––:––");
        QCOMPARE(slotIcon("Away goal").first, "net");
        QCOMPARE(slotIcon("Home goal").first, "puck");
        QCOMPARE(slotIcon("Air horn"), qMakePair(QString("horn"), QString("yellow")));
        // and by the names that the game types have in Swedish (#1015)
        for (const auto &[sv, en] : {std::pair("Måltuta", "Goal horn"), {"Bortamål", "Away goal"}, {"Hemmamål", "Home goal"}, {"Uppvärmning", "Warm-up"}, {"Utvisning", "Penalty"}})
            QCOMPARE(slotIcon(sv), slotIcon(en));
        // the ring of DC-146 is for a goal's song, and not for its horn
        for (const char *name : {"Home goal", "Away goal", "Hemmamål", "Bortamål"})
            QVERIFY2(isGoalsSong(name), name);
        for (const char *name : {"Goal horn", "Måltuta", "Penalty", "Utvisning"})
            QVERIFY2(!isGoalsSong(name), name);
        // a lane's state on its pad
        QCOMPARE(laneView(J(R"({"foreground":{"clip":"a","paused":false}})")).st, "playing");
        QCOMPARE(laneView(J(R"({"foreground":{"clip":"a","paused":true}})")).label, "Paused");
        QCOMPARE(laneView(J(R"({"suspended":{"clip":"a"}})")).label, ""); // its edge says it (#837)
        QCOMPARE(laneView(J(R"({"background":{"clip":"b"},"coming":"b"})")).label, "Loading …");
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
    /// What is said of the sound that is gone (#915): all of the arena's or a part, and what to look at.
    void theSoundThatIsGone() {
        const auto bus = [](const char *state, const char *name) {
            return QString(R"J({"output":{"state":"%1","error":"unplugged"},"outputs":[{"output":1,"name":"%2","state":"%1","muted":false},)J"
                           R"J({"output":2,"name":"Other","state":"lost","muted":true}]})J").arg(state, name);
        };
        const auto of = [](const QString &one, const QString &two) { return soundGone(QJsonDocument::fromJson(QString("{\"1\":%1,\"2\":%2}").arg(one, two).toUtf8()).object()); };
        QVERIFY(!of(bus("ok", "A"), bus("off", "B")).any);
        SoundGone g = of(bus("lost", "A"), bus("lost", "A"));
        QVERIFY(g.any && g.all);
        QCOMPARE(g.names, QStringList{"A"}); // once, and not the muted one
        QCOMPARE(g.why, "unplugged");
        g = of(bus("ok", "A"), bus("missing", "B"));
        QVERIFY(g.any && !g.all); // another bus is heard
        QCOMPARE(g.names, QStringList{"B"});
        QCOMPARE(of(bus("lost", "A"), bus("missing", "B")).names, QStringList({"A", "B"}));
        for (const char *n : {"default", "Desks on the network", "System default (an output)"})
            QVERIFY2(of(bus("missing", n), bus("missing", "")).names.isEmpty(), n); // not a name to look for
        QCOMPARE(of(bus("lost", "System default (Built-in Audio (HDMI))"), bus("ok", "B")).names, QStringList{"Built-in Audio (HDMI)"}); // as Engine names a default that it opened
        g = soundGone(J(R"({"1":{"output":{"state":"lost"}}})")); // an old server
        QVERIFY(g.all && g.names.isEmpty());
    }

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
        QCOMPARE(lookOf(J(R"({"name":"Air horn"})")), qMakePair(QString("horn"), QString("yellow")));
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
    // Requirements: DC-126. An undo's commands, done as the server does them, give the lanes as they were, whatever was done.
    void anUndoBringsTheLanesBack() {
        QRandomGenerator dice(315);
        const auto roll = [&](int n) { return int(dice.bounded(n)); };
        const auto some = [&](int most) {
            QJsonArray l;
            for (int n = roll(most + 1); n > 0; --n) {
                QJsonObject e{{"clip", QString(QChar('a' + roll(4)))}, {"seek", 0}};
                if (roll(3) == 0) {
                    e["seek"] = 1000 * roll(3);
                    e["end"] = 9000;
                }
                if (!l.isEmpty() && roll(3) == 0) {
                    e["auto"] = true;
                    e["mix"] = 1000 * roll(3);
                }
                l << e;
            }
            return l;
        };
        int refused = 0, played = 0;
        for (int round = 0; round < 4000; ++round) {
            QMap<QString, QJsonArray> has, to;
            QMap<QString, QJsonObject> now;
            QString playing;
            for (const char *a : {"1-20", "1-60"}) {
                has[a] = some(6);
                // half of the time a few edits of what is there, else another plan altogether
                to[a] = has[a];
                if (roll(2))
                    to[a] = some(6);
                else if (!to[a].isEmpty())
                    to[a].insert(roll(int(to[a].size())), to[a].takeAt(roll(int(to[a].size()))));
                QJsonObject l{{"played", QJsonArray()}, {"waiting", QJsonArray()}};
                const int p = playing.isEmpty() && roll(2) && !has[a].isEmpty() ? roll(int(has[a].size())) : -1;
                QJsonArray gone, waits;
                for (int i = 0; i < has[a].size(); ++i) {
                    QJsonObject e = has[a][i].toObject();
                    e["place"] = i;
                    if (i < p)
                        gone.prepend(e);
                    else if (i == p)
                        l["foreground"] = e;
                    else
                        waits << e;
                }
                if (p >= 0)
                    playing = a;
                if (!waits.isEmpty())
                    l["background"] = waits.takeAt(0);
                l["waiting"] = waits;
                l["played"] = gone;
                now[a] = l;
            }
            const auto cmds = plansTo(now, to);
            // the song that plays, and the rest of its mix
            QStringList sounds;
            if (!playing.isEmpty()) {
                bool on = false;
                for (const LaneSong &x : laneSongs(now[playing])) {
                    on = x.st == "p" || (on && x.joined);
                    if (on)
                        sounds << songKey(x.e);
                }
            }
            if (!cmds) {
                QVERIFY(!sounds.isEmpty());
                ++refused;
                continue;
            }
            for (const QString &c : *cmds) {
                const QStringList w = c.split(' ');
                QJsonArray &l = has[w[1]];
                const int n = w[w.indexOf("PLAN") + 1].toInt();
                if (w[0] == "CLEAR") {
                    QVERIFY(n >= 1 && n <= l.size());
                    l.removeAt(n - 1);
                } else if (w[0] == "MOVE") {
                    QVERIFY(n >= 1 && n <= l.size());
                    const QJsonValue e = l.takeAt(n - 1);
                    QJsonArray &d = w.contains("TO") ? has[w.last()] : l;
                    const int at = w[4].toInt();
                    QVERIFY(at >= 1 && at <= d.size() + 1);
                    d.insert(at - 1, e);
                } else {
                    QJsonObject e{{"clip", w[2]}, {"seek", 0}};
                    if (w.contains("LENGTH")) {
                        e["seek"] = w[w.indexOf("SEEK") + 1].toInt();
                        e["end"] = e["seek"].toInt() + w[w.indexOf("LENGTH") + 1].toInt();
                    }
                    if (w.contains("AUTO")) {
                        e["auto"] = true;
                        e["mix"] = w.contains("MIX") ? w[w.indexOf("MIX") + 1].toInt() : 0;
                    }
                    if (w.last() == "REPLACE") {
                        QVERIFY(n >= 1 && n <= l.size());
                        l[n - 1] = e;
                    } else {
                        QVERIFY(n >= 1 && n <= l.size() + 1);
                        l.insert(n - 1, e);
                    }
                }
                // the mix that plays is never touched, nor split
                if (!sounds.isEmpty()) {
                    QStringList keys;
                    for (const QJsonValue &e : has[playing])
                        keys << songKey(e.toObject());
                    QVERIFY2(("|" + keys.join('|') + "|").contains("|" + sounds.join('|') + "|"), qPrintable(c));
                }
            }
            for (auto l = to.begin(); l != to.end(); ++l)
                QVERIFY2(samePlan(*l, has[l.key()]), qPrintable(cmds->join(" | ")));
            played += !sounds.isEmpty();
        }
        QVERIFY(refused > 200 && played > 200);
        // a move is a move back, and the song that plays stays where it is
        const QJsonObject lane = J(R"({"played":[{"clip":"a"}],"foreground":{"clip":"b"},"background":{"clip":"c"},"waiting":[{"clip":"d"}]})");
        QCOMPARE(plansTo({{"1-60", lane}}, {{"1-60", planOf(J(R"({"waiting":[{"clip":"b"},{"clip":"a"},{"clip":"c"},{"clip":"d"}]})"))}}).value_or(QStringList("none")),
                 QStringList({"MOVE 1-60 PLAN 1 2"}));
        QVERIFY(!plansTo({{"1-60", lane}}, {{"1-60", planOf(J(R"({"waiting":[{"clip":"a"},{"clip":"c"},{"clip":"d"}]})"))}}));
        // a song that was whole is whole again, and not cut to the points it has in Tracks (#858); where it starts on the lane is left as it is
        const QJsonObject left = J(R"({"starts":{"b":3000},"background":{"clip":"c","seek":0}})");
        QCOMPARE(plansTo({{"1-60", left}}, {{"1-60", planOf(J(R"({"waiting":[{"clip":"a","seek":0},{"clip":"b","seek":0},{"clip":"c","seek":0}]})"))}}).value_or(QStringList("none")),
                 QStringList({"LOADBG 1-60 a SEEK 0 PLAN 1", "LOADBG 1-60 b SEEK 3000 PLAN 2"}));
    }
    // Requirements: DC-127. A cut between two parts that nothing was done to since is healed.
    void aLaneThatPlaysIsStuck() { // #316
        const auto stuck = [](const char *json) { return laneStuck(QJsonDocument::fromJson(json).object()); };
        QCOMPARE(stuck(R"({"name":"Goal"})"), "");
        QCOMPARE(stuck(R"({"name":"Goal","background":{"clip":"a"}})"), "");
        QCOMPARE(stuck(R"({"name":"Goal","foreground":{"clip":"a"}})"), "Goal plays: stop it before you move it");
        QCOMPARE(stuck(R"({"name":"Goal","delay":1.5})"), "Goal plays: stop it before you move it");
        QCOMPARE(stuck(R"({"name":"Goal","foreground":{"clip":"a","paused":true}})"), "Goal is paused: stop it before you move it");
        // held by a stop, or heard in the headphones alone
        QCOMPARE(stuck(R"({"name":"Goal","hold":true,"foreground":{"clip":"a","paused":true}})"), "");
        QCOMPARE(stuck(R"({"name":"Goal","foreground":{"clip":"a","preview":true}})"), "");
        // covered, also under a preview: it comes back
        QCOMPARE(stuck(R"({"name":"Goal","suspended":{"clip":"a"}})"), "Goal is covered and comes back: stop it before you move it");
        QCOMPARE(stuck(R"({"name":"Goal","foreground":{"clip":"b","preview":true},"suspended":{"clip":"a"}})"), "Goal is covered and comes back: stop it before you move it");
    }
    // #341: songs of 60 s, but "short", which is 21 s
    static Extent extent(const QJsonObject &e) {
        const qint64 all = e.value("clip").toString() == "short" ? 21000 : 60000;
        return e.contains("end") ? Extent{e.value("seek").toInteger(), e.value("end").toInteger(), all} : Extent{0, all, all};
    }
    static QString crossed(const char *songs, qint64 ms, bool held = false) {
        const QJsonArray l = QJsonDocument::fromJson(songs).array();
        QJsonObject a = l[0].toObject(), b = l[1].toObject();
        cross(a, b, ms, extent, held);
        return loadAgain("1-60", a, 1).section(' ', 2) + " | " + loadAgain("1-60", b, 2).section(' ', 2);
    }
    /// Requirements: DC-132.
    void aCrossfadeLiesOverTheCut() {
        const char *cut = R"([{"clip":"a","seek":0,"end":20000},{"clip":"a","seek":20000,"end":60000}])";
        QCOMPARE(crossed(cut, 2000), "a SEEK 0 LENGTH 21000 PLAN 1 | a SEEK 19000 LENGTH 41000 AUTO MIX 2000 PAST 1000 1000 PLAN 2");
        // the first is at its end, has little left, or plays: the second gives the rest
        QCOMPARE(crossed(R"([{"clip":"b"},{"clip":"a","seek":20000,"end":60000}])", 2000), "b PLAN 1 | a SEEK 18000 LENGTH 42000 AUTO MIX 2000 PAST 0 2000 PLAN 2");
        QCOMPARE(crossed(R"([{"clip":"short","seek":0,"end":20600},{"clip":"a","seek":20000,"end":60000}])", 2000),
                 "short SEEK 0 LENGTH 21000 PLAN 1 | a SEEK 18400 LENGTH 41600 AUTO MIX 2000 PAST 400 1600 PLAN 2");
        QCOMPARE(crossed(cut, 2000, true), "a SEEK 0 LENGTH 20000 PLAN 1 | a SEEK 18000 LENGTH 42000 AUTO MIX 2000 PAST 0 2000 PLAN 2");
        // the second is at its beginning
        QCOMPARE(crossed(R"([{"clip":"a","seek":0,"end":20000},{"clip":"b"}])", 2000), "a SEEK 0 LENGTH 22000 PLAN 1 | b AUTO MIX 2000 PAST 2000 0 PLAN 2");
        // both: as without a cut
        QCOMPARE(crossed(R"([{"clip":"a"},{"clip":"b"}])", 2000), "a PLAN 1 | b AUTO MIX 2000 PLAN 2");
        // Spotify keeps its part
        QCOMPARE(crossed(R"([{"clip":"a","seek":0,"end":20000},{"clip":"spotify:track:x","seek":20000,"end":60000}])", 2000),
                 "a SEEK 0 LENGTH 20000 PLAN 1 | spotify:track:x SEEK 20000 LENGTH 40000 AUTO MIX 2000 PLAN 2");
        // no longer than the songs allow, and as long as asked for when they do
        for (const qint64 ms : {100, 1001, 5000, 13000, 40000, 200000}) {
            const Extent a{0, 20000, 60000}, b{20000, 30000, 60000};
            const Crossing c = crossingOf(a, b, ms, false);
            QVERIFY(c.ms <= ms && (c.ms == ms || ms > 13000));
            QCOMPARE(c.over + c.sooner, c.ms);
            QVERIFY(c.ms <= 10000 + c.sooner && 2 * c.ms <= 20000 + c.over);
        }
    }
    void aCrossfadeAndBackIsNothing() {
        const char *const pairs[] = {R"([{"clip":"a","seek":0,"end":20000},{"clip":"a","seek":20000,"end":60000}])", R"([{"clip":"a"},{"clip":"b"}])",
                                     R"([{"clip":"a","seek":0,"end":20001},{"clip":"b"}])", R"([{"clip":"short"},{"clip":"b","seek":300,"end":30000}])",
                                     R"([{"clip":"short","seek":0,"end":20900},{"clip":"b","seek":300,"end":30000}])"};
        for (const char *p : pairs)
            for (const qint64 ms : {100, 777, 2000, 9000}) {
                const QJsonArray l = QJsonDocument::fromJson(p).array();
                QJsonObject a = l[0].toObject(), b = l[1].toObject();
                cross(a, b, ms, extent);
                uncross(a, b, extent);
                QCOMPARE(QJsonArray({a, joinedBy(b, "end", 0, a)}), l);
            }
    }
    void aSongLeavesACrossfadeOverACut() {
        const QJsonArray l = QJsonDocument::fromJson(R"([{"clip":"a","seek":0,"end":21000},{"clip":"a","seek":19000,"end":41000,"auto":true,"mix":2000,"past":[1000,1000]},
            {"clip":"a","seek":39000,"end":60000,"auto":true,"mix":2000,"past":[1000,1000]}])").array();
        const auto mv = [&](int n, const QString &to, int at, bool joined) { return moveAlone("1-60", l, n, to, to == "1-60" ? l : QJsonArray(), at, joined, extent, extent); };
        // the one in the middle: both its cuts are back
        QCOMPARE(mv(2, "1-50", 1, false), QStringList({"MOVE 1-60 PLAN 2 1 TO 1-50", "LOADBG 1-60 a SEEK 0 LENGTH 20000 PLAN 1 REPLACE",
                                                      "LOADBG 1-60 a SEEK 40000 LENGTH 20000 AUTO PLAN 2 REPLACE", "LOADBG 1-50 a SEEK 20000 LENGTH 20000 PLAN 1 REPLACE"}));
        // the last one between the first two: their crossfade is over the new cut
        QCOMPARE(mv(3, "1-60", 2, true),
                 QStringList({"MOVE 1-60 PLAN 3 2", "LOADBG 1-60 a SEEK 0 LENGTH 20000 PLAN 1 REPLACE", "LOADBG 1-60 a SEEK 40000 LENGTH 20000 AUTO PLAN 2 REPLACE",
                              "LOADBG 1-60 a SEEK 18000 LENGTH 22000 AUTO MIX 2000 PAST 0 2000 PLAN 3 REPLACE"}));
    }
    void aCutIsHealed() {
        const auto heal = [](const char *songs, int at, qint64 length = 9000) {
            const QJsonObject e = healed(planOf(QJsonObject{{"waiting", QJsonDocument::fromJson(songs).array()}}), at, length);
            return e.isEmpty() ? QString("no") : loadAgain("1-60", e, 1);
        };
        // the whole song again has no part of its own, so it plays out as it did
        QCOMPARE(heal(R"([{"clip":"a","seek":0,"end":4000},{"clip":"a","seek":4000,"end":9000,"auto":true,"mix":0}])", 2), "LOADBG 1-60 a PLAN 1");
        // in a mix: how it comes in is the first's, how it ends the second's
        QCOMPARE(heal(R"([{"clip":"b"},{"clip":"a","seek":1000,"end":4000,"auto":true,"mix":2000},{"clip":"a","seek":4000,"end":8000,"auto":true,"mix":0,"fade":3000}])", 3),
                 "LOADBG 1-60 a SEEK 1000 LENGTH 7000 AUTO MIX 2000 FADE 3000 PLAN 1");
        // trimmed since, another song, a crossfade, a delay, a press between, Spotify, or nothing before it
        QCOMPARE(heal(R"([{"clip":"a","seek":0,"end":3900},{"clip":"a","seek":4000,"end":9000,"auto":true}])", 2), "no");
        QCOMPARE(heal(R"([{"clip":"b","seek":0,"end":4000},{"clip":"a","seek":4000,"end":9000,"auto":true}])", 2), "no");
        QCOMPARE(heal(R"([{"clip":"a","seek":0,"end":4000},{"clip":"a","seek":4000,"end":9000,"auto":true,"mix":500}])", 2), "no");
        QCOMPARE(heal(R"([{"clip":"a","seek":0,"end":4000},{"clip":"a","seek":4000,"end":9000,"auto":true,"delay":500}])", 2), "no");
        QCOMPARE(heal(R"([{"clip":"a","seek":0,"end":4000},{"clip":"a","seek":4000,"end":9000}])", 2), "no");
        QCOMPARE(heal(R"([{"clip":"spotify:track:x","seek":0,"end":4000},{"clip":"spotify:track:x","seek":4000,"end":9000,"auto":true}])", 2), "no");
        QCOMPARE(heal(R"([{"clip":"a","seek":4000,"end":9000,"auto":true}])", 1), "no");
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
        QCOMPARE(setupNote({}, true), "No buses set up — see default.toml where Engine runs");
        QCOMPARE(setupNote(J(R"({"1":{"layers":{}}})"), true), "No shortcuts set up yet");
        QCOMPARE(setupNote(J(R"({"1":{"layers":{"60":{}}}})"), true), "");
    }

    void gameTypes() {
        const QJsonObject file = J(R"({"name":"F10","lanes":[{"lane":"1-10","name":"Warm-up","icon":"loop"},
            {"lane":"1-20","name":"Match music"},{"lane":"2-20","name":"Signal"}]})");
        const QJsonObject plan = J(R"({"name":"F10 poolspel","description":"Pool play","added":[{"lane":"2-20","name":"Signal"}],
            "replaced":[{"lane":"1-10","name":"Warm-up","was":"Intermission"},{"lane":"1-20","name":"Match music","was":"Match music"}],
            "removed":[{"lane":"1-60","name":"Home goal"}],"missing":[{"lane":"1-10","clip":"warmup/anthem"},{"lane":"1-10","clip":"venue:x1","title":"Gone Song"}],"playing":[]})");
        const GameTypePreview p = gameTypePreview(file, plan);
        QCOMPARE(p.name, "F10 poolspel");
        QCOMPARE(p.description, "Pool play");
        QCOMPARE(p.after.size(), 3);
        QCOMPARE(p.after[2].value("name").toString(), "Signal");
        QCOMPARE(p.gone, QStringList({"1-60", "1-10"}));
        QCOMPARE(p.missing, QStringList({"Warm-up: warmup/anthem", "Warm-up: Gone Song"}));
        QVERIFY(!p.mustStop);
        QVERIFY(gameTypePreview(file, J(R"({"playing":["1-20"]})")).mustStop);
        QCOMPARE(gameTypeFile("F14 - Göta"), "F14 - Göta.json");
        QCOMPARE(gameTypeFile("  "), "My game type.json");
        // never out of the folder, never hidden
        QCOMPARE(gameTypeFile("../../F12: a/b"), "F12 a b.json");
        QCOMPARE(gameTypeFile(".."), "My game type.json");
        QCOMPARE(refusalReason("403 GAMETYPE ERROR stop the music first: 1-20 is playing"), "stop the music first: 1-20 is playing");
        QCOMPARE(refusalReason("404 SESSION ERROR"), "");
    }
};

QTEST_GUILESS_MAIN(TestOvcpRules)
#include "tst_ovcprules.moc"
