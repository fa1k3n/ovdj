// The RCP In-game screen's operator rules (DC-24 to DC-30), the cases of the web screen's clients/rcp-web/dev/test.mjs.
#include "rcprules.h"

#include <QDateTime>
#include <QJsonArray>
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

    void padTaps() {
        QCOMPARE(padCommand("playing", "2-10"), "STOP 2-10 MIX 800");
        for (const char *st : {"suspended", "cued", "empty"})
            QCOMPARE(padCommand(st, "1-60"), "PLAY 1-60");
        QCOMPARE(padCommand("cued", "2-10"), "PLAY 2-10 ALONGSIDE");
        QCOMPARE(alongside("1-60"), "");
        QCOMPARE(newGameCommand(J(R"({"name":"Final 3","modified":true})")), "SESSION LOAD \"Final 3\" FRESH");
        QCOMPARE(newGameCommand({}), "SESSION NEW");
        QVERIFY(resendsItself("MATCH READ \"3152-penalty-HAM\"") && resendsItself("MATCH UNREAD x"));
        for (const char *c : {"PLAY 1-60", "STOP 1-60 MIX 0", "PAUSE 1-20", "MIXER 1 DUCK 0.20 300", "MATCH SET HOME 2", "SESSION NEW"})
            QVERIFY2(!resendsItself(c), c);
    }

    void presets() {
        QVERIFY(isPreset(2, 20) && isPreset(2, 90));
        QVERIFY(!isPreset(2, 10) && !isPreset(1, 60) && !isPreset(1, 20));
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
        QCOMPARE(waveBars("goals/a", 10), waveBars("goals/a", 10));
        for (int h : waveBars("goals/a", 50))
            QVERIFY(h >= 18 && h <= 90);
        // the same numbers as the web screen, so a song looks the same there
        QCOMPARE(hash("goals/a"), 2315708579u);
        QCOMPARE(hash("Påhittad"), 3141277308u);
        QCOMPARE(waveBars("goals/a", 6), QList<int>({57, 26, 55, 31, 36, 27}));
        QCOMPARE(title("goals/rock-the-rink"), "Rock The Rink");
        QCOMPARE(title("pause/breathe_instrumental.mp3"), "Breathe Instrumental");
        QCOMPARE(title("spotify:track:x"), "Spotify Track");
        QCOMPARE(mmss(112000), "1:52");
        QCOMPARE(clockInPeriod("27:13", 2), "7:13");
        QCOMPARE(clockInPeriod("12:00", 1), "12:00");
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
        QVERIFY(played(J(R"({"played":[{"clip":"b"}]})"), "b"));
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
};

QTEST_GUILESS_MAIN(TestRcpRules)
#include "tst_rcprules.moc"
