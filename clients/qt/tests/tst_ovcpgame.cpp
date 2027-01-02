// The OVCP In-game screen's model against a fake OVCP server (DC-21 to DC-30): what it shows from the server's state and
// events, what its presses send, "not delivered" with the same REQ id again, keyed updates, the Game sheet.
#include "ovcpcard.h"
#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcpviews.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QFile>
#include <QRegularExpression>
#include <QSettings>
#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

// invented names only
static const char *Channels = R"({
 "1":{"duck":1.0,"output":{"state":"ok","error":null},"layers":{
   "20":{"name":"Break music","color":"#4a7bd0","icon":"star","foreground":null,"suspended":null,"background":{"clip":"pause/breathe"},"waiting":[],"played":[]},
   "50":{"name":"Away goal","foreground":null,"suspended":null,"background":{"clip":"goals/unstoppable"},"waiting":[],"played":[{"clip":"goals/unstoppable"}]},
   "60":{"name":"Home goal","foreground":{"clip":"goals/rock-the-rink","position":86000,"length":198000,"paused":false},"suspended":null,"background":null,"waiting":[],"played":[]}}},
 "2":{"duck":1.0,"output":{"state":"ok","error":null},"layers":{
   "10":{"name":"Crowd SFX","foreground":null,"suspended":null,"background":{"clip":"sfx/crowd"},"waiting":[],"played":[]},
   "30":{"name":"Air horn","foreground":null,"suspended":null,"background":null,"waiting":[],"played":[{"clip":"sfx/air horn"}]},
   "20":{"name":"Goal horn","foreground":null,"suspended":null,"background":{"clip":"sfx/goal-horn"},"waiting":[],"played":[]}}}})";
static const char *Match = R"({"on":true,"game":"1195846","ovr":true,"connected":true,"home":{"name":"Norrtuna HC","code":"NOR"},"away":{"name":"Hamreby IK","code":"HAM"},
 "score":{"home":2,"away":1},"period":2,"clock":"32:47","final":false,"last_update":null,
 "penalties":[{"team":"HAM","side":"away","number":"44","minutes":2,"start":"31:52","end":"33:52"}]})";
static const char *Events[] = {
    R"({"id":"2610-goal-NOR","type":"goal","period":2,"clock":"26:10","team":"NOR","read":true,"details":{"scorer":{"number":19,"first":"Elias","last":"Norrby"},"assists":[{"number":8,"first":"Viktor","last":"Hallén"}],"situation":"EQ"}})",
    R"({"id":"3152-penalty-HAM","type":"penalty","period":2,"clock":"31:52","team":"HAM","read":false,"details":{"penalty":"2 min","minutes":2,"player":{"number":44,"first":"Jonas","last":"Brandell"},"reason":"Hooking"}})",
};
static const char *Roster = R"({"home":{"name":"Norrtuna HC","players":[{"number":1,"first":"Hugo","last":"Ekström","position":"G","line":null},
 {"number":19,"first":"Elias","last":"Norrby","position":"F","line":1},{"number":5,"first":"Albin","last":"Forsgård","position":"D","line":1}],
 "coaches":[{"role":"Head coach","name":"Ekdahl, Mats"}]},"away":null,"referees":["Domarsson, Anna"],"linesmen":[]})";

// a show (#453): five on the card, two matches; invented names only
static const char *ShowChannels = R"({"1": {"duck": 1.0, "layers": {"81": {"name": "Ada Storm", "color": "#f08a6a", "icon": "star", "loop": true, "foreground": null, "suspended": null, "background": {"clip": "themes/ada"}, "waiting": [], "played": []}, "82": {"name": "Bo Berg", "color": "#6fb3f0", "icon": "star", "loop": true, "foreground": null, "suspended": null, "background": {"clip": "sfx/bang"}, "waiting": [{"clip": "themes/bo", "auto": true}], "played": []}, "83": {"name": "Cleo Dunder", "color": "#f08a6a", "icon": "star", "loop": true, "foreground": null, "suspended": null, "background": {"clip": "themes/cleo"}, "waiting": [], "played": []}, "84": {"name": "Dag Eld", "color": "#6fb3f0", "icon": "star", "loop": true, "foreground": null, "suspended": null, "background": {"clip": "themes/dag"}, "waiting": [], "played": []}, "85": {"name": "Eja Frost", "color": "#f08a6a", "icon": "star", "loop": true, "foreground": null, "suspended": null, "background": {"clip": "themes/eja"}, "waiting": [], "played": []}, "10": {"name": "Intermission", "foreground": null, "suspended": null, "background": {"clip": "pause/organ"}, "waiting": [], "played": []}}}, "2": {"duck": 1.0, "layers": {"10": {"name": "Bell", "foreground": null, "suspended": null, "background": {"clip": "sfx/bell"}, "waiting": [], "played": []}}}})";
static const char *ShowCardIs = R"({"people": ["1-81", "1-82", "1-83", "1-84", "1-85"], "matches": [{"name": "", "people": ["1-81", "1-82"]}, {"name": "Title match", "people": ["1-83", "1-84"]}], "now": 1, "came": []})";

class FakeServer : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QList<QTcpSocket *> sockets;
    QStringList lines;   // every line received
    QStringList hold;    // commands whose reply is held back
    QJsonObject channels = QJsonDocument::fromJson(Channels).object();
    QString sport;
    FakeServer() {
        connect(&server, &QTcpServer::newConnection, this, [this] {
            while (QTcpSocket *s = server.nextPendingConnection()) {
                sockets << s;
                connect(s, &QTcpSocket::readyRead, this, [this, s] {
                    while (s->canReadLine())
                        answer(s, QString::fromUtf8(s->readLine()).trimmed());
                });
            }
        });
        server.listen(QHostAddress::LocalHost);
    }
    ~FakeServer() override {
        for (QTcpSocket *s : std::exchange(sockets, {})) {
            s->disconnect(this);
            s->abort();
            delete s;
        }
    }
    QString address() const { return QString("127.0.0.1:%1").arg(server.serverPort()); }
    void push(const QString &name, const QString &json) {
        for (QTcpSocket *s : sockets)
            s->write(QString("101 %1\r\n%2\r\n").arg(name, json).toUtf8());
    }
    /// The commands received, without REQ tags.
    QStringList commands() const {
        QStringList out;
        for (const QString &l : lines)
            out << (l.startsWith("REQ ") ? l.section(' ', 2) : l);
        return out;
    }
    QString state() const {
        QJsonObject m = QJsonDocument::fromJson(Match).object();
        QJsonArray ev;
        for (const char *e : Events)
            ev << QJsonDocument::fromJson(e).object();
        m["events"] = ev;
        QJsonObject all{{"seq", 0}, {"rev", 1}, {"channels", channels}, {"match", m}, {"points", QJsonObject()},
                        {"session", QJsonObject{{"name", "Saturday"}, {"modified", false}}}};
        if (!sport.isEmpty())
            all["sport"] = sport;
        return QString::fromUtf8(QJsonDocument(all).toJson(QJsonDocument::Compact));
    }
    void answer(QTcpSocket *s, const QString &line) {
        lines << line;
        const QString req = line.section(' ', 1, 1), cmd = line.section(' ', 2);
        const QString res = "RES " + req + " ";
        const QString name = cmd.section(' ', 0, 0);
        for (const QString &h : hold)
            if (cmd.startsWith(h))
                return;
        QString out;
        if (name == "HELLO")
            out = res + "201 HELLO OK\r\n{\"server\":\"OV DJ 0.1\",\"protocol\":\"0.1\",\"access\":\"full\"}\r\n";
        else if (name == "SUBSCRIBE")
            out = res + "201 SUBSCRIBE OK\r\n" + state() + "\r\n";
        else if (name == "INFO")
            out = res + "201 INFO OK\r\n" + QJsonDocument(QJsonObject{{"channels", channels}}).toJson(QJsonDocument::Compact) + "\r\n";
        else if (name == "CLS")
            out = res + "200 CLS OK\r\ngoals/rock-the-rink 198000\r\n\"sfx/air horn\" 2000\r\n\r\n";
        else if (cmd == "SESSION LIST")
            out = res + "200 SESSION OK\r\n\r\n";
        else if (cmd == "MATCH LOG")
            out = res + "200 MATCH OK\r\n" + QString(Events[0]) + "\r\n" + QString(Events[1]) + "\r\n\r\n";
        else if (cmd == "MATCH ROSTER")
            out = res + "201 MATCH OK\r\n" + QString(Roster).replace('\n', ' ') + "\r\n";
        else if (cmd == "MATCH GAMES")
            out = res + "201 MATCH OK\r\n[{\"id\":\"1195846\",\"time\":\"10:30\",\"home\":\"Norrtuna HC\",\"away\":\"Hamreby IK\"}]\r\n";
        else if (name == "PING")
            out = res + "201 PING OK\r\nPONG\r\n";
        else if (cmd == "PLAY 1-10")
            out = res + "401 PLAY ERROR\r\n";
        else
            out = res + "202 " + name + " OK\r\n";
        s->write(out.toUtf8());
    }
};

class TestOvcpGame : public QObject {
    Q_OBJECT
    QTemporaryDir dir;
    FakeServer *fake = nullptr;
    OvcpClient *client = nullptr;
    OvcpGame *game = nullptr;

    QStringList keys(KeyedModel *m) {
        QStringList out;
        for (int i = 0; i < m->count(); ++i)
            out << m->get(i).value("key").toString();
        return out;
    }
    bool gotCommand(const QString &c, int ms = 2000) {
        return QTest::qWaitFor([&] { return fake->commands().contains(c); }, ms);
    }

private slots:
    void initTestCase() { QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, dir.path()); }
    void init() {
        QFile::remove(dir.path() + "/ovdj-desktop/desktop.ini");
        fake = new FakeServer;
        client = new OvcpClient;
        client->setLate(30000); // the server is in this program too: when a busy computer holds it up, neither is dead (#632)
        client->setName("desktop-test");
        client->setAddress(fake->address());
        game = new OvcpGame(client);
        client->start();
        QVERIFY(QTest::qWaitFor([&] { return game->up() && game->events()->count() == 2; }, 3000));
    }
    void cleanup() {
        delete game;
        delete client;
        delete fake;
    }

    void padsFromTheLanes() {
        // group by group, the highest layer first; the first is wide. Sound effects are shortcuts as the others (#264)
        QCOMPARE(keys(game->pads()), QStringList({"pad:1-60", "pad:1-50", "pad:1-20", "pad:2-30", "pad:2-20", "pad:2-10"}));
        QVariantMap home = game->pads()->get(0);
        QCOMPARE(home.value("st").toString(), "playing");
        QCOMPARE(home.value("title").toString(), "Rock The Rink");
        QCOMPARE(home.value("across").toInt(), 2);
        QCOMPARE(game->pads()->get(1).value("played").toBool(), true); // cued and played before: gray
        QCOMPARE(game->pads()->get(1).value("icon").toString(), "net");
        // a lane's own colour and icon (#49, #65)
        QCOMPARE(game->pads()->get(2).value("icon").toString(), "star");
        QCOMPARE(game->pads()->get(2).value("color").toString(), "#4a7bd0");
        QCOMPARE(game->pads()->get(4).value("icon").toString(), "horn");
        // now playing: the top lane that plays
        QCOMPARE(game->now().value("title").toString(), "Rock The Rink");
        QCOMPARE(game->now().value("lane").toString(), "Home goal");
        QVERIFY(game->now().value("time").toString().endsWith(" / 3:18"));
        QVERIFY(game->leftText("1-60", "PLAYING").startsWith("PLAYING · 1:5"));
    }

    /// DC-53: the operator's own order, and pads left out; what covers what is the server's all the same.
    void thePadsInTheOperatorsOrderWithoutTheHidden() {
        game->setPadView({"2-10", "1-20", "2-30", "9-90"}, {"1-50", "2-20"}, {});
        // within their groups; those the order does not have come after
        QCOMPARE(keys(game->pads()), QStringList({"pad:1-20", "pad:1-60", "pad:2-10", "pad:2-30"}));
        QCOMPARE(game->now().value("lane").toString(), "Home goal");
        QStringList all;
        for (const OvcpGame::LaneAt &l : game->orderedLanes())
            all << l.addr;
        QCOMPARE(all, QStringList({"1-20", "1-60", "1-50", "2-10", "2-30", "2-20"}));
        game->setPadView({}, {}, {});
        QCOMPARE(keys(game->pads()), QStringList({"pad:1-60", "pad:1-50", "pad:1-20", "pad:2-30", "pad:2-20", "pad:2-10"}));
    }

    void tapsSendWhatThePadSays() {
        game->tapPad("1-60"); // playing: stops, as Fade out does
        QVERIFY(gotCommand("STOP 1-60 MIX 800"));
        game->tapPad("1-50");
        QVERIFY(gotCommand("PLAY 1-50"));
        game->tapPad("2-10"); // another group: it plays with the music
        QVERIFY(gotCommand("PLAY 2-10"));
        game->pauseResume();
        QVERIFY(gotCommand("PAUSE 1-60"));
    }

    /// Requirements: DC-24. What makes the next press the second half of a double tap (#902), and what does not.
    void aDoubleTapIsOnePress() {
        QVERIFY(!game->tappedTwice("1-50"));
        game->pressed("PLAY 1-50 THEN"); // it hands over, and 1-5 has nothing to do with it
        QVERIFY(!game->tappedTwice("1-50") && !game->tappedTwice("1-5"));
        for (const QString stops : {"END", "PAUSE", "SUSPEND"}) {
            game->pressed("PLAY 1-50");
            QVERIFY(game->tappedTwice("1-50") && !game->tappedTwice("1-5"));
            fake->push(stops, R"({"seq":2,"layer":"1-50","clip":"goals/a"})");
            QTRY_VERIFY_WITH_TIMEOUT(!game->tappedTwice("1-50"), 500);
        }
        game->pressed("PLAY 1-50 sfx/horn ONCE");
        QVERIFY(game->tappedTwice("1-50"));
        game->refusedPress("PLAY 1-50 sfx/horn ONCE");
        QVERIFY(!game->tappedTwice("1-50"));
        game->pressed("PLAY 1-50");
        QTest::qWait(1050);
        QVERIFY(!game->tappedTwice("1-50"));
    }

    /// Requirements: DC-24. Two quick presses of a shortcut that plays stop it, and do not start its next song (#965).
    void aDoubleTapThatStopsStartsNothing() {
        QCOMPARE(game->pads()->byKey("pad:1-60").value("st").toString(), "playing");
        game->tapPad("1-60");
        QVERIFY(gotCommand("STOP 1-60 MIX 800"));
        // it has ended, and another waits: this is still the second half
        QJsonObject ch = fake->channels["1"].toObject(), ls = ch["layers"].toObject(), l = ls["60"].toObject();
        l["foreground"] = QJsonValue::Null;
        l["background"] = QJsonObject{{"clip", "goals/unstoppable"}};
        ls["60"] = l;
        ch["layers"] = ls;
        fake->channels["1"] = ch;
        fake->push("END", R"({"seq":2,"layer":"1-60","clip":"goals/rock-the-rink","reason":"STOPPED","fade":800})");
        QTRY_VERIFY(game->channels()["1"].toObject()["layers"].toObject()["60"].toObject()["foreground"].isNull());
        game->tapPad("1-60");
        QTest::qWait(100);
        QVERIFY(!fake->commands().contains("PLAY 1-60"));
        QTest::qWait(1000);
        game->tapPad("1-60");
        QVERIFY(gotCommand("PLAY 1-60"));
        // Fade out is no press of the shortcut, and one that was refused stopped nothing
        game->pressed("STOP 1-50 MIX 800");
        QVERIFY(!game->tappedTwice("1-50"));
        game->pressed("STOP 1-50 MIX 800", true);
        QVERIFY(game->tappedTwice("1-50"));
        game->refusedPress("STOP 1-50 MIX 800");
        QVERIFY(!game->tappedTwice("1-50"));
        // another device starts a song there meanwhile: the next press stops that
        game->pressed("STOP 1-50 MIX 800", true);
        fake->push("PLAY", R"({"seq":3,"layer":"1-50","clip":"goals/a","preview":true})");
        QTest::qWait(50);
        QVERIFY(game->tappedTwice("1-50"));
        fake->push("PLAY", R"({"seq":4,"layer":"1-50","clip":"goals/a"})");
        QTRY_VERIFY_WITH_TIMEOUT(!game->tappedTwice("1-50"), 500);
        // or the paused one goes on
        game->pressed("STOP 1-50 MIX 800", true);
        fake->push("RESUME", R"({"seq":5,"layer":"1-50","clip":"goals/a","position":0})");
        QTRY_VERIFY_WITH_TIMEOUT(!game->tappedTwice("1-50"), 500);
    }

    /// Requirements: DC-24. The connection is lost before the answer (#980): a press that did not get through is made again at once, and one
    /// that did is the first half of a double tap as ever.
    void aPressLostWithTheConnectionIsPressedAgain() {
        const auto again = [&](bool plays) {
            QJsonObject ch = fake->channels["1"].toObject(), ls = ch["layers"].toObject(), l = ls["50"].toObject();
            l["foreground"] = plays ? QJsonValue(QJsonObject{{"clip", "goals/unstoppable"}, {"position", 0}, {"length", 60000}, {"paused", false}}) : QJsonValue::Null;
            ls["50"] = l;
            ch["layers"] = ls;
            fake->channels["1"] = ch;
            QSignalSpy back(client, &OvcpClient::subscribed);
            for (QTcpSocket *s : std::exchange(fake->sockets, {})) {
                s->disconnect(fake);
                s->abort();
                s->deleteLater();
            }
            return back.wait(5000) && QTest::qWaitFor([&] { return (game->pads()->byKey("pad:1-50").value("st").toString() == "playing") == plays; }, 2000);
        };
        const auto was = std::exchange(OvcpGame::twiceMs, 60000); // however long the way back takes
        const auto back = qScopeGuard([&] { OvcpGame::twiceMs = was; });
        fake->hold = {"PLAY 1-50", "STOP 1-50"};
        game->tapPad("1-50");
        QVERIFY(gotCommand("PLAY 1-50"));
        QVERIFY(game->tappedTwice("1-50"));
        QVERIFY(again(false));
        QVERIFY(!game->tappedTwice("1-50"));
        game->tapPad("1-50");
        QTRY_COMPARE(fake->commands().count("PLAY 1-50"), 2);
        QVERIFY(again(true));
        QVERIFY(game->tappedTwice("1-50"));
        // and a stop
        OvcpGame::twiceMs = 0;
        game->tapPad("1-50");
        QVERIFY(gotCommand("STOP 1-50 MIX 800"));
        OvcpGame::twiceMs = 60000;
        QVERIFY(again(true));
        QVERIFY(!game->tappedTwice("1-50"));
        QVERIFY(again(false));
        QVERIFY(game->tappedTwice("1-50"));
    }

    /// Requirements: DC-138. A goal shortcut asks who scored, when players have songs and OVR does not tell.
    void aGoalShortcutAsksWhoScored() {
        // the songs of this test never end, and are pressed again at once (#902)
        const auto was = std::exchange(OvcpGame::twiceMs, 0);
        const auto back = qScopeGuard([&] { OvcpGame::twiceMs = was; });
        const auto count = [&](const QString &c) { return fake->commands().count(c); };
        const auto list = [&](bool on, const QString &choose = R"("choose":1,)") {
            fake->push("AUTOMATION", QString(R"({"instances":[{"id":1,"script":"goal-song","on":%1,"params":{%2"away":"1-50","away_players":[{"number":17,"clip":"sfx/air horn"},{"number":1,"clip":"goals/rock-the-rink"}]}}]})").arg(on ? "true" : "false", choose));
            return QTest::qWaitFor([&] { return !client->state()["automation"].toArray().isEmpty() && client->state()["automation"].toArray().first().toObject()["on"].toBool() == on; }, 2000);
        };
        QVERIFY(list(true));
        // OVR tells: the press plays the team's at once
        QVERIFY(!game->askScorer("1-50"));
        fake->push("OVR", R"({"on":false,"game":"1195846","polling":false,"connected":false})");
        QTRY_VERIFY(!game->sheet().value("show").toBool());
        QVERIFY(game->askScorer("1-50"));
        QVariantList who = game->asking()["players"].toList();
        QCOMPARE(who.size(), 2);
        QCOMPARE(who[0].toMap()["number"].toInt(), 1); // in the order of their numbers
        QCOMPARE(who[1].toMap()["title"].toString(), "Air Horn");
        QCOMPARE(game->asking()["wait"].toInt(), 1000);
        // the player's song, once
        game->scorer(17);
        QVERIFY(game->asking().isEmpty());
        QVERIFY(gotCommand("PLAY 1-50 \"sfx/air horn\" ONCE"));
        // nobody is chosen: the team's, after as long as the automation says (#688)
        game->tapPad("1-50");
        QCOMPARE(game->asking()["addr"].toString(), "1-50");
        QTest::qWait(500);
        QCOMPARE(count("PLAY 1-50"), 0);
        QVERIFY(gotCommand("PLAY 1-50", 1500));
        // a second press: at once
        game->tapPad("1-50");
        game->tapPad("1-50");
        QTRY_COMPARE_WITH_TIMEOUT(count("PLAY 1-50"), 2, 400);
        // somebody types: more time, and then the player it has come to
        game->tapPad("1-50");
        game->holdAsking(1);
        QTest::qWait(1300);
        QCOMPARE(count("PLAY 1-50"), 2);
        QTRY_VERIFY_WITH_TIMEOUT(fake->commands().contains("PLAY 1-50 goals/rock-the-rink ONCE"), 2500);
        // another shortcut, or a stop, is what is wanted: nothing comes after it
        game->tapPad("1-50");
        game->tapPad("1-20");
        QVERIFY(gotCommand("PLAY 1-20"));
        game->tapPad("1-50");
        game->stopMusic();
        QVERIFY(game->asking().isEmpty());
        QTest::qWait(1200);
        QCOMPARE(count("PLAY 1-50"), 2);
        // 5 s when it does not say, never less for typing, and no more than there may be
        const auto waits = [&](const QString &choose) {
            fake->push("AUTOMATION", R"({"instances":[]})");
            if (!QTest::qWaitFor([&] { return client->state()["automation"].toArray().isEmpty(); }, 2000) || !list(true, choose) || !game->askScorer("1-50"))
                return -1;
            game->holdAsking(1);
            return game->asking()["wait"].toInt();
        };
        QCOMPARE(waits(""), 5000);
        game->dropAsking();
        QCOMPARE(waits(R"("choose":60,)"), 15000);
        game->dropAsking();
        // switched off, it asks nothing
        QVERIFY(list(false));
        QVERIFY(!game->askScorer("1-50"));
        QVERIFY(!game->askScorer("1-20"));
    }

    /// #266: a stopped song keeps its shortcut until it has faded out; a press then starts the next song.
    void aStoppedSongIsShownUntilItHasFadedOut() {
        const auto pad = [&] { return game->pads()->byKey("pad:1-60"); };
        const QString song = pad().value("song").toString();
        QCOMPARE(pad().value("st").toString(), "playing");
        QJsonObject ch = fake->channels["1"].toObject(), ls = ch["layers"].toObject(), l = ls["60"].toObject();
        l["foreground"] = QJsonValue::Null;
        ls["60"] = l;
        ch["layers"] = ls;
        fake->channels["1"] = ch;
        fake->push("END", QString(R"({"seq":2,"layer":"1-60","clip":"%1","reason":"STOPPED","fade":900})").arg(song));
        QTest::qWait(300); // the lane is read again: nothing sounds on it
        QVERIFY(game->channels()["1"].toObject()["layers"].toObject()["60"].toObject()["foreground"].isNull());
        QCOMPARE(pad().value("st").toString(), "playing");
        QCOMPARE(pad().value("song").toString(), song);
        QCOMPARE(pad().value("label").toString(), "PLAYING");
        // DC-164: the bar stays until it is silent
        QVERIFY(!game->now().value("has").toBool() && game->now().value("heard").toBool());
        QCOMPARE(game->now().value("goesClip").toString(), song);
        game->tapPad("1-60");
        QVERIFY(gotCommand("PLAY 1-60"));
        QTRY_VERIFY_WITH_TIMEOUT(pad().value("st").toString() != "playing", 2000);
        QVERIFY(game->leaving("1-60").isEmpty() && !game->now().value("heard").toBool());
        // silent sooner than its END said: Stop now (#280)
        fake->push("END", QString(R"({"seq":3,"layer":"1-60","clip":"%1","reason":"STOPPED","fade":8000})").arg(song));
        QTRY_COMPARE(pad().value("st").toString(), "playing");
        fake->push("HUSH", R"({"seq":4,"fade":0})");
        QTRY_VERIFY_WITH_TIMEOUT(pad().value("st").toString() != "playing", 1000);
    }

    /// DC-95: with a microphone Announce is held, and the server lowers the music; without one, or when it is not ready, as ever.
    void announceIsHeldToTalk() {
        struct Mic : OvcpGame::Talker {
            bool is = false;
            QList<bool> held;
            bool ready() const override { return is; }
            void hold(bool down) override { held << down; }
        } mic;
        QVERIFY(!game->talk(true));
        game->setTalker(&mic);
        QVERIFY(!game->talk(true));
        QCOMPARE(game->announce().value("title").toString(), "Announce");
        mic.is = true;
        game->talkChanged();
        QCOMPARE(game->announce().value("title").toString(), "Hold to talk");
        QVERIFY(game->talk(true) && !game->talk(true)); // the deck's key and the screen's at once: once
        QCOMPARE(game->announce().value("title").toString(), "Talking");
        QVERIFY(game->announce().value("on").toBool());
        // it is gone while held: letting go still counts
        mic.is = false;
        QVERIFY(game->talk(false));
        QCOMPARE(mic.held, QList<bool>({true, false}));
        // another desk
        fake->push("TALK", R"({"seq":1,"screen":"tablet","channel":1})");
        QTRY_COMPARE(game->announce().value("title").toString(), "tablet is talking");
        fake->push("TALK", R"({"seq":2,"screen":null,"channel":1})");
        QTRY_COMPARE(game->announce().value("title").toString(), "Announce");
        QVERIFY(!fake->commands().contains("MIXER 1 DUCK 0.20 300"));
        // the fallback when the microphone fails: down is down and up is up
        game->duckHeld(true);
        QVERIFY(gotCommand("MIXER 1 DUCK 0.20 300"));
        game->duckHeld(false);
        QVERIFY(gotCommand("MIXER 2 DUCK 1.0 800"));
        game->setTalker(nullptr);
    }

    /// DC-95, DC-151, #873: another shortcut pressed while Announce is held does not keep it on the air.
    void announceIsLetGoOfAfterAnotherPress() {
        struct Mic : OvcpGame::Talker {
            bool is = true;
            QList<bool> held;
            bool ready() const override { return is; }
            void hold(bool down) override { held << down; }
        } mic;
        const Shortcuts::List was = game->shortcutList();
        Shortcuts::List l = was;
        l << Shortcuts::Shortcut{"s1", "Second", "", "", 'S', {0, 20}, {{"announce", "hold"}}};
        game->setShortcuts(l);
        game->setTalker(&mic);
        QVERIFY(game->hold("announce", true));
        game->tapSlot(1);
        QVERIFY(gotCommand("PLAY 1-50"));
        QVERIFY(game->hold("announce", false));
        QCOMPARE(mic.held, QList<bool>({true, false}));
        QVERIFY(!game->hold("announce", false)); // once
        // two at once: the last one ends it, in either order
        for (const auto &[first, last] : {std::pair("announce", "s1"), std::pair("s1", "announce")}) {
            mic.held.clear();
            game->hold("announce", true);
            game->hold("s1", true);
            game->hold(first, false);
            game->press(first);
            QCOMPARE(mic.held, QList<bool>({true}));
            game->hold(last, false);
            game->press(last);
            QCOMPARE(mic.held, QList<bool>({true, false}));
        }
        // the shortcut is taken away while it is held
        mic.held.clear();
        game->hold("s1", true);
        game->setShortcuts(was);
        QCOMPARE(mic.held, QList<bool>({true, false}));
        // the deck's own key talks already: it is that key's to end
        mic.held.clear();
        QVERIFY(game->talk(true));
        game->hold("announce", true);
        game->hold("announce", false);
        game->press("announce");
        QCOMPARE(mic.held, QList<bool>({true}));
        game->talk(false);
        QVERIFY(!fake->commands().join('\n').contains("DUCK"));
        // without a microphone the music comes back
        game->setTalker(nullptr);
        game->setShortcuts(l);
        QVERIFY(game->hold("s1", true));
        QVERIFY(gotCommand("MIXER 1 DUCK 0.20 300"));
        game->tapSlot(1);
        QVERIFY(game->hold("s1", false));
        QVERIFY(gotCommand("MIXER 1 DUCK 1.0 800"));
        game->press("s1");
        game->setShortcuts(was);
    }

    // Requirements: DC-164. A song that has just begun is stopped too, also before the lanes are read again.
    void stopNowKnowsOfASongThatHasJustBegun() {
        const auto c = connect(client, &OvcpClient::event, this, [this](const QString &name) {
            if (name == "PLAY")
                game->stopNow();
        });
        fake->push("PLAY", R"({"seq":1,"layer":"1-20","clip":"pause/organ-loop"})");
        QVERIFY(gotCommand("STOP 1-20 MIX 0"));
        disconnect(c);
    }

    /// Requirements: DC-30. A stop or Pause pressed again is a new press: music may have been started since (#880).
    void aLostStopPressedAgainIsANewPress_data() {
        QTest::addColumn<QString>("cmd");
        QTest::addColumn<QString>("key");
        QTest::newRow("Fade out") << "STOP 1-60 MIX 800" << "stop#1-60";
        QTest::newRow("Stop now") << "STOP 1-60 MIX 0" << "stopnow#1-60";
        QTest::newRow("Pause") << "PAUSE 1-60" << "pause";
    }
    void aLostStopPressedAgainIsANewPress() {
        QFETCH(QString, cmd);
        QFETCH(QString, key);
        const auto press = [&] { key == "pause" ? game->pauseResume() : key.startsWith("stop#") ? game->stopMusic() : game->stopNow(); };
        const auto sent = [&] { return fake->lines.filter(" " + cmd); };
        const QJsonObject plays = fake->channels;
        // the lane as it is when the press has arrived, and with the next song started
        const auto lanes = [&](bool arrived) {
            fake->channels = plays;
            if (arrived) {
                QJsonObject bus = plays["1"].toObject(), layers = bus["layers"].toObject(), lane = layers["60"].toObject(), fg = lane["foreground"].toObject();
                fg["paused"] = true;
                lane["foreground"] = key == "pause" ? QJsonValue(fg) : QJsonValue();
                layers["60"] = lane;
                bus["layers"] = layers;
                fake->channels["1"] = bus;
            }
            fake->push("LANE", R"({"seq":1,"layer":"1-60","name":"Home goal"})");
            return QTest::qWaitFor([&] { return (game->now()["cmd"].toString() == "PAUSE 1-60") == !arrived; }, 2000);
        };
        fake->hold = {cmd};
        // the music plays when the mark comes, also when it is another song: the press is for that
        press();
        QTRY_COMPARE(sent().size(), 1);
        QVERIFY(lanes(true));
        QVERIFY(lanes(false));
        QTRY_VERIFY_WITH_TIMEOUT(game->undelivered().contains(key), 4000);
        press();
        QTRY_COMPARE(sent().size(), 2);
        QVERIFY(sent()[0].section(' ', 1, 1) != sent()[1].section(' ', 1, 1));
        // the lanes show that it arrived: nothing is left to press again
        QTRY_VERIFY_WITH_TIMEOUT(game->undelivered().contains(key), 4000);
        QVERIFY(lanes(true));
        QTRY_VERIFY(!game->undelivered().contains(key));
    }

    /// Requirements: DC-30. Stop now while nothing plays (a fade is heard) and lost: said, as the lanes cannot show it.
    void aStopThatTheLanesCannotShowIsMarkedToo() {
        fake->channels["1"] = QJsonDocument::fromJson(R"({"duck":1,"layers":{"60":{"name":"Home goal","foreground":null}}})").object();
        fake->push("LANE", R"({"seq":1,"layer":"1-60","name":"Home goal"})");
        QTRY_VERIFY(!game->now()["has"].toBool());
        fake->hold = {"STOP"};
        game->stopNow();
        QVERIFY(gotCommand("STOP 1-60 MIX 0"));
        QTRY_VERIFY_WITH_TIMEOUT(game->undelivered().contains("stopnow#1-60"), 4000);
        fake->hold.clear();
        game->stopNow();
        QTRY_VERIFY(game->undelivered().isEmpty());
    }

    /// Requirements: DC-30. A song that waits where it was stopped (`HOLD`): the mark of a lost stop goes when the song is gone, and not before.
    void aLostStopOfASongThatWaits() {
        const auto lane = [&](const char *foreground) {
            fake->channels["1"] = QJsonDocument::fromJson(QByteArray(R"({"duck":1,"layers":{"60":{"name":"Home goal","hold":true,"foreground":)") + foreground + "}}}").object();
            fake->push("LANE", R"({"seq":1,"layer":"1-60","name":"Home goal"})");
        };
        lane(R"({"clip":"a","paused":true})");
        QTRY_COMPARE(game->now()["cmd"].toString(), QString("RESUME 1-60"));
        fake->hold = {"STOP"};
        game->stopMusic();
        QTRY_VERIFY_WITH_TIMEOUT(game->undelivered().contains("stop#1-60"), 4000);
        QTest::qWait(600); // over some ticks
        QVERIFY(game->undelivered().contains("stop#1-60"));
        lane("null");
        QTRY_VERIFY(game->undelivered().isEmpty());
    }

    /// Requirements: DC-30. Stop now is pressed for another lane than the one it is marked for: the mark goes.
    void aPressClearsTheMarksOfItsButton() {
        const auto lanes = [&](const char *second) {
            fake->channels["1"] = QJsonDocument::fromJson(QByteArray(R"({"duck":1,"layers":{"20":{"name":"A","foreground":null},"60":{"name":"B","foreground":)") + second + "}}}").object();
            fake->push("LANE", R"({"seq":1,"layer":"1-60","name":"B"})");
        };
        lanes("null");
        QTRY_VERIFY(!game->now()["has"].toBool());
        fake->hold = {"STOP"};
        game->stopNow();
        QTRY_VERIFY_WITH_TIMEOUT(game->undelivered().contains("stopnow#1-20"), 4000);
        fake->hold.clear();
        lanes(R"({"clip":"a","paused":false})");
        QTRY_VERIFY(game->now()["has"].toBool());
        game->stopNow();
        QVERIFY(gotCommand("STOP 1-60 MIX 0"));
        QTRY_VERIFY(game->undelivered().isEmpty());
    }

    /// Requirements: DC-30. Pressed again at once, and that one is answered: the first says nothing more.
    void anOlderPressMarksNothing() {
        fake->hold = {"STOP"};
        game->stopNow();
        QVERIFY(gotCommand("STOP 1-60 MIX 0"));
        fake->hold.clear();
        game->stopNow();
        QTest::qWait(3600);
        QVERIFY(game->undelivered().isEmpty());
    }

    void stopAndAnnounceOnEveryChannel() {
        game->stopMusic();
        QVERIFY(gotCommand("STOP 1-60 MIX 800"));
        game->stopNow();
        QVERIFY(gotCommand("STOP 1-60 MIX 0"));
        game->announcePress();
        QVERIFY(gotCommand("MIXER 1 DUCK 0.20 300") && gotCommand("MIXER 2 DUCK 0.20 300"));
        // the server says it is ducked: the next press brings it back
        fake->push("MIXER", R"({"seq":1,"channel":1,"property":"DUCK","level":0.2,"duration":300})");
        QVERIFY(QTest::qWaitFor([&] { return game->announce().value("on").toBool(); }, 2000));
        QCOMPARE(game->announce().value("title").toString(), "Announcing");
        QCOMPARE(game->announce().value("sub").toString(), "Music at 20%. Tap to bring it back");
        game->announcePress();
        QVERIFY(gotCommand("MIXER 1 DUCK 1.0 800"));
        // Songs equally loud (DC-63): on the songs' channel only, not on the sound effects'.
        QVERIFY(!game->loudnessOn());
        game->setLoudnessOn(true);
        QVERIFY(gotCommand("MIXER 1 LOUDNESS -18"));
        fake->push("MIXER", R"({"seq":2,"channel":1,"property":"LOUDNESS","target":-18.0})");
        QTRY_VERIFY(game->loudnessOn());
        game->setLoudness(-15);
        QVERIFY(gotCommand("MIXER 1 LOUDNESS -15"));
        fake->push("LOUDNESS", R"({"seq":3,"measured":3,"of":5})");
        QTRY_COMPARE(game->loudnessMeasured().value("of").toInt(), 5);
        game->setLoudnessOn(false);
        QVERIFY(gotCommand("MIXER 1 LOUDNESS OFF"));
        // DC-80: the server reads its music folder while the desk is connected
        QCOMPARE(game->reading(), QString());
        fake->push("READING", R"({"seq":4,"read":120,"of":2000})");
        QTRY_COMPARE(game->reading(), QString("Reading the music: 120 of 2000"));
        fake->push("READING", R"({"seq":5,"read":null})");
        QTRY_COMPARE(game->reading(), QString());
        game->setDuck(35);
        QCOMPARE(game->duck(), 35);
        QSettings s(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop");
        QCOMPARE(s.value("ingame/duck").toInt(), 35);
    }

    /// DC-163, DC-164: what is armed comes with the state and with its event; one press arms, and the shortcuts say how they go over.
    void aTransitionIsArmed() {
        const auto button = [&](const QString &sid) {
            for (int i = 0; i < game->buttons()->count(); ++i)
                if (game->buttons()->get(i).value("sid") == sid)
                    return game->buttons()->get(i);
            return QVariantMap();
        };
        fake->push("TRANSITION", R"({"kind":"cut"})");
        QTRY_VERIFY(button("cut").value("lit").toBool());
        QVERIFY(!button("crossfade").value("lit").toBool() && !button("beat").value("lit").toBool());
        QVERIFY(button("cut").value("small").toBool());
        QCOMPARE(button("cut").value("icon").toString(), "tcut");
        QCOMPARE(game->pads()->get(1).value("how").toString(), "");
        game->press("crossfade");
        QVERIFY(gotCommand("TRANSITION ARM CROSSFADE 4000"));
        fake->push("TRANSITION", R"({"kind":"crossfade","length":4000})");
        QTRY_VERIFY(button("crossfade").value("lit").toBool() && !button("cut").value("lit").toBool());
        game->press("beat");
        QVERIFY(gotCommand("TRANSITION ARM BEAT 8"));
        // another length than any shortcut has: it is still a crossfade that is armed
        fake->push("TRANSITION", R"({"kind":"crossfade","length":7000})");
        QTest::qWait(100);
        QVERIFY(button("crossfade").value("lit").toBool());
        QCOMPARE(OvcpRules::armCommand("next", {{"kind", "cut"}}), QString("TRANSITION ARM CROSSFADE 4000"));
        QCOMPARE(OvcpRules::armCommand("next", {{"kind", "crossfade"}, {"length", 7000}}), QString("TRANSITION ARM BEAT 8"));
        QCOMPARE(OvcpRules::armCommand("next", {{"kind", "beat"}}), QString("TRANSITION ARM CUT"));
        // while something plays: how each would come in; the one that plays says nothing
        QJsonObject one = fake->channels["1"].toObject(), layers = one["layers"].toObject(), home = layers["60"].toObject();
        const QJsonObject before = fake->channels["1"].toObject();
        home["foreground"] = QJsonObject{{"clip", "goals/rock-the-rink"}, {"position", 5000}, {"length", 60000}};
        layers["60"] = home;
        one["layers"] = layers;
        fake->channels["1"] = one;
        fake->push("BEATS", R"({"layer":"1-60"})");
        fake->push("TRANSITION", R"({"kind":"beat","beats":8,"length":4000,"lanes":["1-20"]})");
        const auto how = [&](const QString &addr) { return game->padOf(addr).value("how").toString(); };
        QTRY_COMPARE_WITH_TIMEOUT(how("1-20"), QString("beat"), 3000);
        QCOMPARE(how("1-60"), QString());
        QVERIFY(game->now().value("has").toBool() && game->now().value("heard").toBool());
        QCOMPARE(game->now().value("name").toString(), "Home goal");
        fake->push("TRANSITION", R"({"kind":"beat","beats":8,"length":4000,"lanes":[]})");
        QTRY_COMPARE(how("1-20"), QString("crossfade")); // it cannot meet the beat
        fake->push("TRANSITION", R"({"kind":"cut"})");
        QTRY_COMPARE(how("1-20"), QString());
        fake->channels["1"] = before;
        fake->push("BEATS", R"({"layer":"1-60"})");
        QTest::qWait(300);
    }

    /// DC-97: a lane that hands over, the marks on the pads, and a song that begins a moment after it is told.
    void handOver() {
        QVERIFY(!game->canHandOver("1-60"));
        QCOMPARE(game->pads()->get(0).value("then").toString(), "");
        game->handOverFrom("1-60"); // nothing goes out
        QJsonObject one = fake->channels["1"].toObject(), layers = one["layers"].toObject(), home = layers["60"].toObject();
        home["then"] = QJsonObject{{"lane", "1-20"}, {"beat", 8}};
        home["match"] = "ON";
        layers["60"] = home;
        one["layers"] = layers;
        fake->channels["1"] = one;
        const int events = game->events()->count();
        fake->push("BEATS", R"({"layer":"1-60","match":"ON"})");
        QVERIFY(QTest::qWaitFor([&] { return game->canHandOver("1-60"); }, 2000));
        QCOMPARE(game->events()->count(), events); // no event of the match
        QVERIFY(QTest::qWaitFor([&] { return !game->pads()->get(0).value("then").toString().isEmpty(); }, 2000)); // shown soon after (#278)
        const QVariantMap goal = game->pads()->get(0), rest = game->pads()->get(2);
        QCOMPARE(goal.value("then").toString(), "Break music");
        QCOMPARE(goal.value("beat").toBool(), true);
        QCOMPARE(goal.value("thenIcon"), game->pads()->get(2).value("icon"));
        QCOMPARE(goal.value("thenColor"), game->pads()->get(2).value("color"));
        QCOMPARE(rest.value("addr").toString(), "1-20");
        QCOMPARE(rest.value("label").toString(), "NEXT");
        QVERIFY(!fake->commands().join('|').contains("THEN"));
        game->handOverFrom("1-60");
        QVERIFY(gotCommand("PLAY 1-60 THEN"));
        // it comes in later than it is told: its time stands still until then
        layers["60"] = QJsonObject{{"name", "Home goal"}};
        layers["20"] = QJsonObject{{"name", "Break music"}, {"foreground", QJsonObject{{"clip", "pause/breathe"}, {"position", 5000}, {"length", 60000}}}};
        one["layers"] = layers;
        fake->channels["1"] = one;
        fake->push("PLAY", R"({"layer":"1-20","clip":"pause/breathe","position":5000,"length":60000,"in":1200})");
        QVERIFY(QTest::qWaitFor([&] { return game->pads()->get(2).value("st") == "playing"; }, 1000));
        QCOMPARE(game->position("1-20"), 5000);
        QTest::qWait(300);
        QCOMPARE(game->position("1-20"), 5000);
        QTRY_VERIFY_WITH_TIMEOUT(game->position("1-20") > 5100, 2500);
        QVERIFY(game->position("1-20") < 6500);
    }

    /// DC-97: what did not start with a shortcut, or has nothing to go over to, is said.
    void whatDidNotStartIsSaid() {
        fake->push("WARNING", R"({"message":"Horn did not start with Home goal: it has no song to play"})");
        QTRY_COMPARE_WITH_TIMEOUT(game->warning(), "Horn did not start with Home goal: it has no song to play", 2000);
        fake->push("WARNING", R"({"message":"Home goal has nothing to go over to: Break music has no song to play"})");
        QTRY_COMPARE_WITH_TIMEOUT(game->warning(), "Home goal has nothing to go over to: Break music has no song to play", 2000);
    }

    void aPressWithoutAReplyIsNotDeliveredAndGoesAgainWithItsId() {
        fake->hold = {"PLAY 1-50"};
        QSignalSpy nd(game, &OvcpGame::undeliveredChanged);
        game->tapPad("1-50");
        QVERIFY(gotCommand("PLAY 1-50"));
        QVERIFY(QTest::qWaitFor([&] { return game->undelivered().contains("pad:1-50"); }, 4000));
        const QString first = fake->lines.filter(" PLAY 1-50").last().section(' ', 1, 1);
        fake->hold.clear();
        game->tapPad("1-50"); // again: the same REQ id, so it runs once if the first did land
        QVERIFY(QTest::qWaitFor([&] { return fake->lines.filter(" PLAY 1-50").size() == 2; }, 2000));
        QCOMPARE(fake->lines.filter(" PLAY 1-50").last().section(' ', 1, 1), first);
        QVERIFY(QTest::qWaitFor([&] { return !game->undelivered().contains("pad:1-50"); }, 2000));
        // a refused press: a toast and a red flash
        QSignalSpy toast(game, &OvcpGame::toast);
        QSignalSpy refused(game, &OvcpGame::refused);
        fake->channels["1"] = QJsonDocument::fromJson(R"({"duck":1,"layers":{"10":{"name":"Intermission"}}})").object();
        fake->push("LANE", R"({"seq":2,"layer":"1-10","name":"Intermission"})");
        QVERIFY(QTest::qWaitFor([&] { return !game->pads()->byKey("pad:1-10").isEmpty(); }, 2000));
        game->tapPad("1-10");
        QVERIFY(QTest::qWaitFor([&] { return !refused.isEmpty(); }, 2000));
        QCOMPARE(refused.first().value(0).toString(), "pad:1-10");
    }

    // DC-26 (#278): a flood of events is shown a few times, never once for each; all it tells is there at the end, and the lanes
    // are read again while it goes on.
    void aFloodOfEventsIsShownTogether() {
        QSignalSpy shown(game, &OvcpGame::changed);
        const QString state = QString::fromUtf8(QJsonDocument(QJsonObject{{"channels", fake->channels}}).toJson(QJsonDocument::Compact));
        for (int i = 0; i < 300; ++i) {
            fake->push("STATE", state);
            fake->push("MIXER", QString(R"({"channel":1,"property":"DUCK","level":%1})").arg(i == 299 ? 0.25 : 1.0));
        }
        QVERIFY(QTest::qWaitFor([&] { return game->announce().value("on").toBool(); }, 5000));
        QVERIFY2(shown.count() < 100, qPrintable(QString::number(shown.count())));
        const qsizetype before = fake->commands().count("INFO");
        for (int i = 0; i < 60; ++i) { // closer together than the pause before the lanes are read
            fake->push("LOADBG", R"({"layer":"1-20","clip":"pause/organ"})");
            QTest::qWait(10);
        }
        QVERIFY(fake->commands().count("INFO") > before);
        fake->push("MIXER", R"({"channel":1,"property":"DUCK","level":1})");
        QVERIFY(QTest::qWaitFor([&] { return !game->announce().value("on").toBool(); }, 2000));
    }

    /// DC-58: the cover's crossfade is known from the first moment that the next song is shown, also when it is the clock's tick that shows it.
    void aMixIsWholeAtEveryTick() {
        const auto lane = [this](const char *json) {
            QJsonObject all = fake->channels, ch = all.value("1").toObject(), layers = ch.value("layers").toObject();
            layers["60"] = QJsonDocument::fromJson(json).object();
            ch["layers"] = layers;
            all["1"] = ch;
            fake->channels = all;
        };
        lane(R"({"name":"Home goal","foreground":{"clip":"goals/rock-the-rink","seek":0,"end":3000,"length":3000,"position":1400,"paused":false},"suspended":null,
            "background":{"clip":"pause/organ-loop","auto":true,"mix":1500,"fade":3000,"seek":10000,"end":19000},"waiting":[],"played":[]})");
        fake->push("STATE", fake->state());
        QVERIFY(QTest::qWaitFor([&] { return game->now().value("time").toString().endsWith(" / 0:11"); }, 2000));
        lane(R"({"name":"Home goal","foreground":{"clip":"pause/organ-loop","auto":true,"mix":1500,"fade":3000,"seek":10000,"end":19000,"length":19000,"position":10000,"paused":false},
            "suspended":null,"background":null,"waiting":[],"played":[{"clip":"goals/rock-the-rink","seek":0,"end":3000}]})");
        // told just after the screen was drawn: the next drawing waits, and the clock ticks before it
        connect(game, &OvcpGame::changed, fake, [this] { fake->push("STATE", fake->state()); }, Qt::SingleShotConnection);
        QTimer often;
        connect(&often, &QTimer::timeout, game, [this] { QMetaObject::invokeMethod(game, "onTick"); });
        QVariantMap first;
        connect(game, &OvcpGame::ticked, &often, [&] {
            if (first.isEmpty() && game->now().value("clip") == "pause/organ-loop")
                first = game->now();
        });
        often.start(0);
        fake->push("TRANSITION", "{}");
        QVERIFY(QTest::qWaitFor([&] { return !first.isEmpty(); }, 2000));
        QCOMPARE(first.value("fade").toInt(), 1500);
        QVERIFY2(first.value("time").toString().endsWith(" / 0:11"), qPrintable(first.value("time").toString()));
    }

    void updatesKeepTheRows() {
        const int made = game->pads()->created();
        // the server's state again and again (#12): the pads stay the same rows
        for (int i = 0; i < 20; ++i) {
            fake->push("LOADBG", QString(R"({"seq":%1,"layer":"1-20","clip":"pause/organ"})").arg(10 + i));
            fake->push("TIME", QString(R"({"seq":%1,"layer":"1-60","position":%2})").arg(40 + i).arg(90000 + i * 50));
        }
        QVERIFY(QTest::qWaitFor([&] { return fake->commands().count("INFO") >= 1; }, 2000));
        QTest::qWait(150);
        QCOMPARE(game->pads()->created(), made);
        QCOMPARE(game->pads()->count(), 6); // Effects' three too (#264)
    }

    void theGameSheet() {
        // events from MATCH LOG, the first unread marked
        QCOMPARE(keys(game->events()), QStringList({"e:2610-goal-NOR", "e:3152-penalty-HAM"}));
        QVariantMap goal = game->events()->get(0), pen = game->events()->get(1);
        QCOMPARE(goal.value("who").toString(), "#19 Elias Norrby");
        QCOMPARE(goal.value("more").toString(), "ass #8 Viktor Hallén");
        QVERIFY(goal.value("read").toBool());
        QCOMPARE(pen.value("more").toString(), "2 min, Hooking");
        QVERIFY(pen.value("next").toBool());
        QCOMPARE(game->sheet().value("unread").toInt(), 1);
        // a click strikes a row through on every screen
        game->clickRow("e:3152-penalty-HAM");
        QVERIFY(gotCommand("MATCH READ 3152-penalty-HAM"));
        game->clickRow("e:2610-goal-NOR"); // read already: nothing
        QTest::qWait(100);
        QVERIFY(!fake->commands().contains("MATCH READ 2610-goal-NOR"));
        game->undoRow("e:2610-goal-NOR");
        QVERIFY(gotCommand("MATCH UNREAD 2610-goal-NOR"));
        // a new event while another tab shows: a count on Events
        game->selectTab("home");
        fake->push("MATCH", R"({"seq":3,"id":"3405-goal-NOR","type":"goal","clock":"34:05","team":"NOR","read":false,"details":{}})");
        QVERIFY(QTest::qWaitFor([&] { return game->sheet().value("badge").toInt() == 1; }, 2000));
        // the line-up in read-out order: goalies, line 1 (forwards first), coaches
        QStringList lu;
        for (int i = 0; i < game->lineup()->count(); ++i)
            lu << game->lineup()->get(i).value("number").toString() + game->lineup()->get(i).value("label").toString();
        QCOMPARE(lu, QStringList({"GOALIES", "#1", "LINE 1", "#19", "#5", "COACHES", ""}));
        game->clickRow("home:#19");
        QVERIFY(game->rowRead("home:#19"));
        QSettings s(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop");
        QCOMPARE(s.value("ingame/lu/1195846").toStringList(), QStringList({"home:#19"}));
        game->undoRow("home:#19");
        QVERIFY(!game->rowRead("home:#19"));
        // the away line-up is not published
        game->selectTab("away");
        QCOMPARE(game->lineup()->count(), 0);
        QVERIFY(game->sheet().value("msg").toMap().value("title").toString().startsWith("Line-up "));
        game->selectTab("events");
        QCOMPARE(game->sheet().value("badge").toInt(), 0);
        // sizes, kept
        game->setSheetMode("collapsed");
        QCOMPARE(game->sheet().value("tab").toString(), "");
        game->setSheetMode("open");
        QCOMPARE(game->sheetHeight(700, 816), 300);
        QCOMPARE(game->sheetHeight(700, 768), 254);
        game->setSheetHeight(400);
        QCOMPARE(game->sheetHeight(700, 816), 400);
        QCOMPARE(game->sheetHeight(500, 816), 270);   // never more than the stage leaves
        QCOMPARE(s.value("ingame/sheeth").toInt(), 400);
    }

    /// DC-35: the Game sheet follows the server's OVR connection (#40), whoever turns it.
    void theGameSheetFollowsTheServersOvrConnection() {
        QVERIFY(game->sheet().value("show").toBool());
        fake->push("OVR", R"({"seq":50,"on":false,"game":"1195846","polling":false,"connected":false,"last_update":null})");
        QVERIFY(QTest::qWaitFor([&] { return !game->sheet().value("show").toBool(); }, 2000));
        fake->push("OVR", R"({"seq":51,"on":true,"game":"1195846","polling":true,"connected":true,"last_update":null})");
        QVERIFY(QTest::qWaitFor([&] { return game->sheet().value("show").toBool(); }, 2000));
    }

    /// DC-81: the score says what feeds it and when that is stale, and shows the match data's own score when it differs.
    void theScoreSaysWhereItComesFrom() {
        QCOMPARE(game->score().value("source").toString(), "OVR");
        fake->push("MATCHINFO", R"({"seq":50,"gametime":{"adapter":"ovr","state":"stale"},"matchdata":{"adapter":"ovr","state":"stale","score":{"home":2,"away":1}},"mismatch":false})");
        QVERIFY(QTest::qWaitFor([&] { return game->score().value("warn").toBool(); }, 2000));
        QCOMPARE(game->score().value("source").toString(), "No answer from OVR");
        QVERIFY(game->score().value("ovr").toBool());
        QVERIFY(game->live().startsWith("wait|No answer from OVR"));
        QCOMPARE(game->score().value("record").toString(), "");
        game->scoreByHand();
        QVERIFY(QTest::qWaitFor([&] { return fake->commands().contains("MATCH GAMETIME OFF"); }, 2000));
        fake->push("MATCHINFO", R"({"seq":51,"score":{"home":3,"away":1},"gametime":{"adapter":null,"state":null},"matchdata":{"adapter":"ovr","state":"ok","score":{"home":2,"away":1}},"mismatch":true})");
        QVERIFY(QTest::qWaitFor([&] { return game->score().value("record").toString() == "OVR has 2–1"; }, 2000));
        QCOMPARE(game->score().value("source").toString(), "By hand");
        QVERIFY(!game->score().value("ovr").toBool() && !game->score().value("warn").toBool());
        QVERIFY(game->sheet().value("show").toBool());
        // no match data: no Game sheet, though OVR gives the score
        fake->push("MATCHINFO", R"({"seq":52,"gametime":{"adapter":"ovr","state":"ok"},"matchdata":{"adapter":null,"state":null,"score":null},"mismatch":false})");
        QVERIFY(QTest::qWaitFor([&] { return !game->sheet().value("show").toBool(); }, 2000));
    }

    /// The other sites' games (#467): handball on Profixio, basketball on Genius Sports.
    // Requirements: DC-182
    void theOtherSitesGames() {
        fake->push("MATCHINFO", R"({"seq":50,"period":1,"clock":"18:10","gametime":{"adapter":"profixio","state":"ok"},"matchdata":{"adapter":"profixio","state":"stale","score":{"home":9,"away":5}},"mismatch":true})");
        QVERIFY(QTest::qWaitFor([&] { return game->score().value("source").toString() == "Profixio"; }, 2000));
        QVERIFY(game->sheet().value("show").toBool());
        QCOMPARE(game->score().value("record").toString(), "Profixio has 9–5");
        QVERIFY(!game->score().value("ppHome").toBool()); // a suspension is no power play
        QVERIFY(game->live().startsWith("wait|No answer from Profixio"));
        QCOMPARE(game->site(), "profixio");
        fake->push("MATCHINFO", R"({"seq":51,"gametime":{"adapter":"genius","state":"ok"},"matchdata":{"adapter":"genius","state":"ok","score":null},"mismatch":false})");
        const auto event = [&](int seq, const char *id, const char *type, const char *details) {
            fake->push("MATCH", QString(R"({"seq":%1,"id":"%2","type":"%3","period":1,"clock":"05:02","team":"TES","details":%4})").arg(seq).arg(id, type, details).toUtf8());
        };
        event(52, "g1", "goal", R"({"score":[2,0],"points":2,"situation":"2P","scorer":{"number":11,"first":"Alva","last":"Exempel"},"assists":[]})");
        event(53, "g2", "goal", R"({"score":[5,0],"points":3,"situation":"3P","scorer":{"number":9,"first":"Saga","last":"Testlund"},"assists":[]})");
        event(54, "g3", "goal", R"({"score":[6,0],"situation":"FT","scorer":{"number":9,"first":"Saga","last":"Testlund"},"assists":[]})");
        event(55, "g4", "foul", R"({"player":{"number":23,"first":"Ines","last":"Mallare"},"reason":"personal"})");
        event(56, "g5", "goal", R"({"score":[1,0],"situation":"7M","scorer":{"number":7,"first":"Mira","last":"Testlund"},"assists":[]})");
        const auto row = [&](const QString &id) {
            auto *m = game->events();
            for (int i = 0; i < m->rowCount(); ++i) {
                QStringList out;
                const auto names = m->roleNames();
                QVariantMap r;
                for (auto it = names.begin(); it != names.end(); ++it)
                    r[it.value()] = m->data(m->index(i), it.key());
                if (r.value("eid") == id)
                    return QStringList{r.value("type").toString(), r.value("who").toString(), r.value("more").toString(), r.value("tag").toString()};
            }
            return QStringList();
        };
        QVERIFY(QTest::qWaitFor([&] { return !row("g5").isEmpty(); }, 2000));
        QCOMPARE(row("g1"), (QStringList{"BASKET", "#11 Alva Exempel", "", ""}));
        QCOMPARE(row("g2"), (QStringList{"BASKET", "#9 Saga Testlund", "", "3P"}));
        QCOMPARE(row("g3"), (QStringList{"BASKET", "#9 Saga Testlund", "", "FT"}));
        QCOMPARE(row("g4"), (QStringList{"FOUL", "#23 Ines Mallare", "personal", ""}));
        QCOMPARE(row("g5"), (QStringList{"GOAL", "#7 Mira Testlund", "", "7M"}));
    }

    /// The words before a game go by the site it is on, also with its time by hand or from the scoreboard (#649).
    // Requirements: DC-182
    void theWordsAreTheSports() {
        const auto top = [&] { return game->score().value("top").toString(); };
        const auto feeds = [&](int seq, const char *time, const char *data, const char *source) {
            fake->push("OVR", QString(R"({"seq":%1,"on":true,"source":"%2","game":"1195846","polling":true,"connected":true,"last_update":null})").arg(seq).arg(source).toUtf8());
            fake->push("MATCHINFO", QString(R"({"seq":%1,"score":{"home":0,"away":0},"period":0,"clock":null,"penalties":[],"gametime":{"adapter":%2,"state":null},"matchdata":{"adapter":%3,"state":null}})").arg(seq + 1).arg(time, data).toUtf8());
        };
        QTRY_VERIFY(game->score().value("clock").toString() != "");
        feeds(60, "null", R"("profixio")", "profixio");
        QTRY_COMPARE(top(), "Start");
        feeds(62, "null", R"("ovr")", "ovr");
        QTRY_COMPARE(top(), "Puck drop");
        feeds(64, R"("gpio")", R"("genius")", "genius");
        QTRY_COMPARE(top(), "Start");
        // no site at all: the game type's sport, and here it has none
        feeds(66, "null", "null", "profixio");
        QTRY_COMPARE(top(), "Puck drop");
        fake->push("GAMETYPE", R"({"seq":68,"sport":"handball"})");
        QTRY_COMPARE(top(), "Start");
    }

    void theScoreBar() {
        const QVariantMap s = game->score();
        QCOMPARE(s.value("homeCode").toString(), "NOR");
        QCOMPARE(s.value("home").toInt(), 2);
        QCOMPARE(s.value("clock").toString(), "12:47");
        QCOMPARE(s.value("top").toString(), "Period 2");
        QCOMPARE(s.value("penAway").toStringList().value(0).left(8), "#44 · 1:");
        QVERIFY(s.value("ppHome").toBool());
        QVERIFY(!s.value("ppAway").toBool());
        fake->push("MATCHINFO", R"({"seq":4,"score":{"home":3,"away":1},"clock":"34:05"})");
        QVERIFY(QTest::qWaitFor([&] { return game->score().value("home").toInt() == 3; }, 2000));
        // the score by hand: the editor starts from the score, each press sends it
        game->toggleScoreEditor();
        QCOMPARE(game->edit().value("home").toInt(), 3);
        game->editScore("away", 1);
        QVERIFY(gotCommand("MATCH SET AWAY 2"));
        game->editScore("home", -1);
        QVERIFY(gotCommand("MATCH SET HOME 2"));
        game->closeScoreEditor();
        QVERIFY(game->edit().isEmpty());
    }

    /// DC-23, DC-125, #874: an answer that is lost with the connection is not waited for: what the engine says counts again.
    void anAnswerLostWithTheConnection() {
        fake->push("OVR", R"({"on":false,"game":"1195846","polling":false,"connected":false})");
        game->toggleScoreEditor();
        fake->hold = QStringList{"MATCH SET", "MIXER"};
        game->editScore("home", 1);
        QVERIFY(gotCommand("MATCH SET HOME 3"));
        game->setFader(1, 0.5);
        QVERIFY(gotCommand("MIXER 1 MASTERVOLUME 0.50"));
        const auto asked = fake->commands().count("MATCH GAMES");
        for (QTcpSocket *s : std::exchange(fake->sockets, {}))
            s->disconnectFromHost();
        QTRY_VERIFY(!game->up());
        QTRY_VERIFY_WITH_TIMEOUT(game->up(), 5000);
        QTRY_COMPARE(fake->commands().count("MATCH GAMES"), asked + 1);
        fake->hold.clear();
        game->toggleScoreEditor();
        if (game->edit().isEmpty())
            game->toggleScoreEditor();
        fake->push("MATCHINFO", R"({"seq":4,"score":{"home":7,"away":1}})");
        QTRY_COMPARE(game->edit().value("home").toInt(), 7);
        game->editScore("home", 1);
        QVERIFY(gotCommand("MATCH SET HOME 8"));
        fake->push("MIXER", R"({"seq":5,"channel":1,"property":"MASTERVOLUME","level":0.9})");
        const auto level = [&] {
            for (const QVariant &v : game->mixer().value("strips").toList())
                if (v.toMap().value("ch").toInt() == 1)
                    return v.toMap().value("level").toDouble();
            return -1.0;
        };
        QTRY_COMPARE(level(), 0.9);
    }

    /// DC-138, #877: the goal song that is not delivered is marked on the shortcut that was pressed, also one made in the editor.
    void aGoalSongNotDeliveredIsMarkedOnItsShortcut() {
        fake->push("OVR", R"({"on":false,"game":"1195846","polling":false,"connected":false})");
        fake->push("AUTOMATION", R"({"instances":[{"id":1,"script":"goal-song","on":true,"params":{"choose":5,"away":"1-50","away_players":[{"number":17,"clip":"sfx/air horn"}]}}]})");
        QTRY_VERIFY(!client->state()["automation"].toArray().isEmpty());
        QTRY_VERIFY(!game->sheet().value("show").toBool());
        game->setShortcuts({Shortcuts::Shortcut{"s1", "Goal", "", "", 'M', {0, 0}, {{"play", "1-50"}}}});
        fake->hold = QStringList{"PLAY"};
        game->press("s1");
        QVERIFY(!game->asking().isEmpty());
        game->scorer(17);
        QTRY_COMPARE_WITH_TIMEOUT(game->undelivered(), QStringList{"pad:s1"}, 5000);
        // and it stays when something happens on another lane
        fake->push("LANE", R"({"seq":5,"layer":"2-20","name":"Goal horn 5"})");
        QTest::qWait(600);
        QCOMPARE(game->undelivered(), QStringList{"pad:s1"});
    }

    /// The engine has a show, and this app its card.
    void show(const QJsonObject &card) {
        fake->channels = QJsonDocument::fromJson(ShowChannels).object();
        fake->sport = "wrestling";
        game->setCard(card);
        client->askState();
        QTRY_VERIFY(!game->card().isEmpty() && game->lane("1-81").value("name") == "Ada Storm");
    }
    /// The song of a lane, as the engine has it and tells of it; null: it has ended.
    void plays(const QString &addr, bool on, const char *reason = "STOPPED") {
        const QString layer = addr.section('-', 1);
        QJsonObject ch = fake->channels["1"].toObject(), layers = ch["layers"].toObject(), l = layers[layer].toObject();
        l["foreground"] = on ? QJsonValue(QJsonObject{{"clip", "themes/x"}, {"position", 0}, {"length", 60000}, {"paused", false}}) : QJsonValue::Null;
        layers[layer] = l, ch["layers"] = layers, fake->channels["1"] = ch;
        fake->push(on ? "PLAY" : "END", QString(R"({"layer":"%1","clip":"themes/x","position":0,"length":60000,"reason":"%2"})").arg(addr, reason));
    }
    QStringList came() const { return game->cardIs()["came"].toVariant().toStringList(); }
    static QJsonObject theCard() { return QJsonDocument::fromJson(ShowCardIs).object(); }
    QVariantMap pad(const QString &sid) const {
        for (int i = 0; i < game->pads()->count(); ++i)
            if (game->pads()->get(i).value("sid") == sid)
                return game->pads()->get(i);
        return {};
    }

    /// DC-166, DC-167: the two of the match that is now, and the next match in the same places.
    void theCardOfAShow() {
        QVERIFY(game->card().isEmpty());
        show(theCard());
        QCOMPARE(pad("entrance1").value("name").toString(), "Ada Storm");
        QCOMPARE(pad("entrance1").value("label").toString(), "ENTRANCE");
        // the sting is not what is shown: the theme is
        QCOMPARE(pad("entrance2").value("song").toString(), "themes/bo");
        const QVariantMap next = game->card().value("next").toMap();
        QCOMPARE(next.value("n").toInt(), 2);
        QCOMPARE(next.value("name").toString(), "Title match");
        QCOMPARE(game->card().value("people").toList().size(), 5);
        QVERIFY(game->hasShortcut("1-85")); // under Someone else
        for (int i = 0; i < game->pads()->count(); ++i)
            QVERIFY(game->pads()->get(i).value("addr") != "1-83");
        // F1 and F2 are the two, whatever the match
        game->tapSlot(1);
        QVERIFY(gotCommand("PLAY 1-82"));
        // who interrupts is not of this match, and one who is only listened to has not come in
        fake->push("PLAY", R"({"layer":"1-82","clip":"themes/bo","position":0,"length":60000,"preview":true})");
        plays("1-85", true);
        plays("1-81", true);
        QTRY_COMPARE(came(), QStringList({"1-81"}));
        QTRY_COMPARE(pad("entrance1").value("st").toString(), "playing");
        // the next match: the engine is told nothing, and nobody of it has come in
        const auto told = fake->commands().filter(QRegularExpression("^(CARD|STOP|PLAY|LANE)")).size();
        game->press("nextmatch");
        QCOMPARE(pad("entrance1").value("name").toString(), "Cleo Dunder");
        QVERIFY(came().isEmpty());
        plays("1-83", true);
        QTRY_COMPARE(came(), QStringList({"1-83"}));
        plays("1-83", false);
        QTRY_COMPARE(pad("entrance1").value("label").toString(), "HAS COME IN");
        QVERIFY(pad("entrance1").value("been").toBool() && !pad("entrance2").value("been").toBool());
        // the last one: nothing more to go to
        QVERIFY(game->card().value("next").toMap().isEmpty());
        game->press("nextmatch");
        QCOMPARE(game->cardIs()["now"].toInt(), 2);
        QCOMPARE(fake->commands().filter(QRegularExpression("^(CARD|STOP|PLAY|LANE)")).size(), told);
        QSignalSpy asked(game, &OvcpGame::someoneAsked);
        game->press("someone");
        QCOMPARE(asked.count(), 1);
        // this computer remembers it, and a new game begins it again
        {
            OvcpGame again(client);
            QCOMPARE(again.cardIs(), game->cardIs());
        }
        game->cardAgain();
        QCOMPARE(game->cardIs()["now"].toInt(), 1);
        QVERIFY(came().isEmpty());
    }

    /// DC-167: a lane that goes on to its next song by itself is no entrance; a press after it was stopped is.
    void aLaneThatGoesOnIsNoEntrance() {
        QJsonObject c = theCard();
        c["matches"] = QJsonArray{QJsonObject{{"name", ""}, {"people", QJsonArray{"1-81"}}}, QJsonObject{{"name", ""}, {"people", QJsonArray{"1-81", "1-82"}}}};
        show(c);
        plays("1-81", true);
        QTRY_VERIFY(game->lane("1-81").value("foreground").isObject());
        game->goMatch(2);
        plays("1-81", false, "FINISHED");
        plays("1-81", true);
        QTest::qWait(150);
        QVERIFY(came().isEmpty());
        plays("1-81", false);
        plays("1-81", true);
        QTRY_COMPARE(came(), QStringList({"1-81"}));
    }

    /// DC-166: the card follows the lanes, and another desk's game type hides it.
    void theCardIsOfAShowOnly() {
        show(theCard());
        fake->push("LANE", R"({"layer":"1-82","removed":true})");
        QTRY_COMPARE(game->cardIs()["people"].toArray(), (QJsonArray{"1-81", "1-83", "1-84", "1-85"}));
        game->cardMoved("1-83", "1-88");
        QCOMPARE(game->cardIs()["matches"].toArray()[1].toObject()["people"].toArray(), (QJsonArray{"1-88", "1-84"}));
        fake->sport.clear();
        client->askState();
        QTRY_VERIFY(game->card().isEmpty());
        QVERIFY(!game->onCard("1-81"));
        QVERIFY(!pad("1-81").isEmpty()); // a shortcut of its own, as every lane has
        QVERIFY(pad("nextmatch").isEmpty());
        // what does not hold together is mended
        game->setCard({{"people", QJsonArray{"1-81", "1-81", 3}}, {"matches", QJsonArray{QJsonObject{{"people", QJsonArray{"1-81", "1-99"}}}}}, {"now", 7}, {"came", QJsonArray{"1-99"}}});
        QCOMPARE(game->cardIs(), (QJsonObject{{"people", QJsonArray{"1-81"}}, {"matches", QJsonArray{QJsonObject{{"name", ""}, {"people", QJsonArray{"1-81"}}}}}, {"now", 1}, {"came", QJsonArray()}}));
        game->setCard({});
        QVERIFY(game->cardIs().isEmpty());
    }

    /// DC-167: five in a match: the fifth takes the place of one who has come in and is not heard, and nobody else moves.
    void moreInAMatchThanThereIsRoomFor() {
        QJsonObject c = theCard();
        c["matches"] = QJsonArray{QJsonObject{{"name", ""}, {"people", QJsonArray{"1-81", "1-82", "1-83", "1-84", "1-85"}}}};
        show(c);
        const auto who = [&] {
            QStringList out;
            for (const char *id : {"entrance1", "entrance1/2", "entrance2", "entrance2/2"})
                out << pad(id).value("addr").toString();
            return out;
        };
        const QStringList first = who();
        QCOMPARE(QSet<QString>(first.begin(), first.end()), (QSet<QString>{"1-81", "1-82", "1-83", "1-84"}));
        // one comes in, and is heard: the place is kept
        const QString one = first[2];
        plays(one, true);
        QTRY_COMPARE(pad("entrance2").value("st").toString(), "playing");
        QCOMPARE(who(), first);
        plays(one, false);
        QStringList then = first;
        then[2] = "1-85";
        QTRY_COMPARE(who(), then);
    }

    /// DC-168: the card is changed here, and only the lanes are the engine's.
    void theCardIsMade() {
        show(theCard());
        OvcpViews views(client, game);
        OvcpCard card(client, game, &views);
        const auto is = [&](int n) { return game->cardIs()["matches"].toArray()[n - 1].toObject()["people"].toArray(); };
        card.addMatch();
        QCOMPARE(game->cardIs()["matches"].toArray().size(), 3);
        QVERIFY(game->cardIs()["matches"].toArray()[2].isObject());
        card.removeMatch(3);
        card.put("1-85", 3); // past the last: a new match
        QCOMPARE(is(3), QJsonArray{"1-85"});
        card.trade("1-85", 3, 1);
        QCOMPARE(is(1), (QJsonArray{"1-81", "1-82", "1-85"}));
        QVERIFY(is(3).isEmpty());
        const QJsonObject same = game->cardIs();
        card.put("1-85", 1); // in it already
        card.put("9-90", 1); // nobody on the card
        QCOMPARE(game->cardIs(), same);
        // the one that is now stays now, wherever it goes
        card.moveMatch(1, 3);
        QCOMPARE(game->cardIs()["now"].toInt(), 3);
        card.moveMatch(1, 2);
        QCOMPARE(game->cardIs()["now"].toInt(), 3);
        card.removeMatch(1);
        QCOMPARE(game->cardIs()["now"].toInt(), 2);
        card.removeMatch(2); // the last, and it was now
        QCOMPARE(game->cardIs()["now"].toInt(), 1);
        card.removeMatch(1);
        QCOMPARE(game->cardIs()["now"].toInt(), 0);
        QVERIFY(card.sent.isEmpty()); // the engine knows no card
        // a wrestler is a lane
        card.save({}, {{"name", "Fia \"Fury\" Gran"}, {"color", OvcpCard::blue()}, {"sting", "sfx/bang"}, {"theme", "themes/fia"}});
        QTRY_VERIFY2(card.sent.contains("LOADBG 1-95 sfx/bang PLAN 1"), qPrintable(card.sent.join(" | ")));
        QVERIFY(card.sent.contains("LANE ADD 1-95 \"Fia \\\"Fury\\\" Gran\" LOOP ON COLOR #6fb3f0 ICON star"));
        QVERIFY2(card.sent.last().startsWith("LOADBG 1-95 themes/fia AUTO"), qPrintable(card.sent.last()));
        QVERIFY(game->onCard("1-95"));
        QCOMPARE(game->cardIs()["people"].toArray().size(), 6);
    }

    void offlineThenBack() {
        QSignalSpy changed(game, &OvcpGame::changed);
        const quint16 port = fake->server.serverPort();
        delete fake;
        fake = nullptr;
        QVERIFY(QTest::qWaitFor([&] { return !game->up(); }, 3000));
        QVERIFY(game->wasUp());
        // a press while away: not delivered at once
        game->tapPad("1-50");
        QVERIFY(QTest::qWaitFor([&] { return game->undelivered().contains("pad:1-50"); }, 500));
        fake = new FakeServer;
        fake->server.close();
        QVERIFY(fake->server.listen(QHostAddress::LocalHost, port));
        QVERIFY(QTest::qWaitFor([&] { return game->up(); }, 8000));
    }
};

QTEST_GUILESS_MAIN(TestOvcpGame)
#include "tst_ovcpgame.moc"
