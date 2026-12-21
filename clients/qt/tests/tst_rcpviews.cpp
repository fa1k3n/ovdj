// The other views on RCP (#23) and Settings › Game type (#49, #65) against a fake RCP server: what Planning, Tracks,
// Sessions and Settings show from the server's state, and what their presses send.
#include "rcpclient.h"
#include "rcpgame.h"
#include "rcpgametypes.h"
#include "rcpviews.h"

#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QSettings>
#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

// invented names only
static const char *Channels = R"({
 "1":{"duck":1.0,"output":{"state":"ok","error":null},"layers":{
   "20":{"name":"Break music","auto":true,"color":"#a99cf0","icon":"pause","foreground":null,"suspended":null,"background":{"clip":"pause/breathe"},
         "waiting":[{"clip":"pause/organ"},{"clip":"pause/skate"},{"clip":"spotify:track:abc"}],"played":[{"clip":"pause/intro"}],"starts":{"pause/breathe":12000},"ends":{"pause/breathe":150000}},
   "60":{"name":"Home goal","foreground":{"clip":"goals/rock-the-rink","position":86000,"length":198000,"paused":false},"suspended":null,"background":null,"waiting":[],"played":[]}}},
 "2":{"duck":1.0,"output":{"state":"ok","error":null},"layers":{
   "20":{"name":"Goal horn","pad":true,"foreground":null,"suspended":null,"background":{"clip":"sfx/goal-horn"},"waiting":[],"played":[]}}}})";

class FakeServer : public QObject {
public:
    QTcpServer server;
    QList<QTcpSocket *> sockets;
    QStringList lines;
    QJsonObject channels = QJsonDocument::fromJson(Channels).object();
    QString session = R"({"name":"Saturday","modified":false})";
    bool gamesRefused = false;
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
    QStringList commands() const {
        QStringList out;
        for (const QString &l : lines)
            out << (l.startsWith("REQ ") ? l.section(' ', 2) : l);
        return out;
    }
    void answer(QTcpSocket *s, const QString &line) {
        lines << line;
        const QString req = line.section(' ', 1, 1), cmd = line.section(' ', 2);
        const QString res = "RES " + req + " ";
        const QString name = cmd.section(' ', 0, 0);
        const QString chans = QJsonDocument(QJsonObject{{"channels", channels}}).toJson(QJsonDocument::Compact);
        QString out;
        if (name == "HELLO")
            out = res + "201 HELLO OK\r\n{\"server\":\"RinkDJ 0.1\",\"protocol\":\"0.1\",\"access\":\"full\"}\r\n";
        else if (name == "SUBSCRIBE")
            out = res + "201 SUBSCRIBE OK\r\n" + chans.chopped(1) + ",\"seq\":0,\"rev\":1,\"session\":" + session +
                  ",\"match\":{\"home\":{\"name\":\"Norrtuna HC\",\"code\":\"NOR\"},\"away\":null,\"score\":{\"home\":2,\"away\":1},\"period\":2},"
                  "\"streaming\":{\"spotify\":{\"service\":\"spotify\",\"state\":\"out\"}}}\r\n";
        else if (name == "INFO")
            out = res + "201 INFO OK\r\n" + chans + "\r\n";
        else if (name == "CLS")
            out = res + "200 CLS OK\r\ngoals/rock-the-rink 198000\r\npause/breathe 180000\r\n\r\n";
        else if (cmd == "STREAMING TRACKS")
            out = res + "200 STREAMING OK\r\n{\"clip\":\"spotify:track:abc\",\"title\":\"Skate On\",\"artist\":\"The Blades\",\"length\":200000}\r\n\r\n";
        else if (cmd == "SESSION LIST")
            out = res + "200 SESSION OK\r\n{\"name\":\"Saturday\",\"saved\":1766230000,\"game\":\"1198283\",\"score\":{\"home\":2,\"away\":1},"
                        "\"home\":{\"name\":\"Norrtuna HC\",\"code\":\"NOR\"},\"away\":null,\"songs\":12,\"lanes\":7}\r\n"
                        "{\"name\":\"Final 3\",\"saved\":1766130000,\"game\":null,\"score\":{\"home\":0,\"away\":0}}\r\n\r\n";
        else if (cmd.startsWith("SESSION SAVE \"Final 3\"") && !cmd.endsWith("OVERWRITE"))
            out = res + "403 SESSION ERROR\r\n";
        else if (cmd.startsWith("STREAMING LINK"))
            out = res + "201 STREAMING OK\r\n[{\"clip\":\"spotify:track:t1\",\"title\":\"One\",\"artist\":\"A\",\"length\":1000},{\"clip\":\"spotify:track:t2\",\"title\":\"Two\",\"artist\":\"A\",\"length\":1000}]\r\n";
        else if (cmd == "STREAMING SPOTIFY LOGIN")
            out = res + "201 STREAMING OK\r\nhttps://accounts.example/authorize?x=1\r\n";
        else if (cmd.startsWith("GAMETYPE CHECK"))
            out = res + "201 GAMETYPE OK\r\n{\"name\":\"Normal match\",\"description\":\"An example\",\"added\":[],\"replaced\":[],\"removed\":[{\"lane\":\"1-60\",\"name\":\"Home goal\"}],"
                        "\"missing\":[{\"lane\":\"1-20\",\"clip\":\"pause/organ-loop\"}],\"playing\":[]}\r\n";
        else if (cmd.startsWith("GAMETYPE LOAD"))
            out = res + "201 GAMETYPE OK\r\n{\"name\":\"Normal match\",\"lanes\":9,\"missing\":[{\"lane\":\"1-20\",\"clip\":\"pause/organ-loop\"}]}\r\n";
        else if (cmd.startsWith("GAMETYPE GET"))
            out = res + "201 GAMETYPE OK\r\n{\"format\":\"rinkdj-game-type\",\"version\":1,\"name\":\"Saturday\",\"lanes\":[{\"lane\":\"1-20\",\"name\":\"Break music\"}]}\r\n";
        else if (cmd == "MATCH GAMES")
            out = res + (gamesRefused ? QString("501 MATCH FAILED\r\n")
                                      : QString("201 MATCH OK\r\n[{\"id\":\"1195846\",\"time\":\"10:30\",\"home\":\"Testby HC\",\"away\":\"Provstads IF\","
                                                "\"league\":\"U14 Grupp B\",\"arena\":\"Testhallen\",\"status\":\"later\"}]\r\n"));
        else if (name == "PING")
            out = res + "201 PING OK\r\nPONG\r\n";
        else
            out = res + "202 " + name + " OK\r\n";
        s->write(out.toUtf8());
    }
};

class TestRcpViews : public QObject {
    Q_OBJECT
    QTemporaryDir dir;
    FakeServer *fake = nullptr;
    RcpClient *client = nullptr;
    RcpGame *game = nullptr;
    RcpViews *views = nullptr;
    RcpGameTypes *types = nullptr;

    bool gotCommand(const QString &c, int ms = 2000) {
        return QTest::qWaitFor([&] { return fake->commands().contains(c); }, ms);
    }
    QVariantMap laneOf(const QString &addr) {
        for (const QVariant &v : views->lanes())
            if (v.toMap().value("addr") == addr)
                return v.toMap();
        return {};
    }

private slots:
    void initTestCase() { QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, dir.path()); }
    void init() {
        fake = new FakeServer;
        client = new RcpClient;
        client->setName("desktop-test");
        client->setAddress(fake->address());
        game = new RcpGame(client, true);
        views = new RcpViews(client, game);
        types = new RcpGameTypes(client, game);
        client->start();
        QVERIFY(QTest::qWaitFor([&] { return game->up() && views->lanes().size() == 3 && views->sessions().size() == 2; }, 3000));
    }
    void cleanup() {
        delete types;
        delete views;
        delete game;
        delete client;
        delete fake;
    }

    void lanesAsInGameShowsThem() {
        QStringList names;
        for (const QVariant &v : views->lanes())
            names << v.toMap().value("name").toString();
        // the slot pads, the highest layer first; the sound effects last
        QCOMPARE(names, QStringList({"Home goal", "Break music", "Goal horn"}));
        const QVariantMap brk = laneOf("1-20");
        QCOMPARE(brk.value("color").toString(), "#a99cf0");
        QCOMPARE(brk.value("icon").toString(), "pause");
        QVERIFY(brk.value("auto").toBool());
        QCOMPARE(brk.value("played").toInt(), 1);
        QCOMPARE(brk.value("total").toInt(), 5);
        const QVariantList songs = brk.value("songs").toList();
        QCOMPARE(songs[0].toMap().value("st").toString(), "x");
        QCOMPARE(songs[1].toMap().value("title").toString(), "Breathe");
        QCOMPARE(songs[1].toMap().value("st").toString(), "n");
        QCOMPARE(songs[1].toMap().value("start").toDouble(), 12.0);
        QCOMPARE(songs[1].toMap().value("end").toDouble(), 150.0);
        QCOMPARE(songs[2].toMap().value("end").toDouble(), 0.0);
        QCOMPARE(songs[1].toMap().value("length").toDouble(), 180.0);
        QVERIFY(QTest::qWaitFor([&] { return laneOf("1-20").value("songs").toList()[4].toMap().value("title") == "Skate On"; }, 2000));
        QCOMPARE(laneOf("1-20").value("songs").toList()[4].toMap().value("artist").toString(), "The Blades");
        QCOMPARE(laneOf("1-20").value("songs").toList()[4].toMap().value("src").toString(), "spotify");
        QVERIFY(laneOf("2-20").value("pad").toBool());
        QVERIFY(views->playing());
        QCOMPARE(views->session().value("name").toString(), "Saturday");
        QCOMPARE(views->teams().value("home").toString(), "Norrtuna HC");
        QCOMPARE(views->spotify().value("state").toString(), "out");
        QCOMPARE(views->sessions()[0].toMap().value("game").toString(), "1198283");
        QCOMPARE(views->sessions()[1].toMap().value("game").toString(), "");
        // the teams shown when it was saved, and its songs (#77); an older server says neither
        QCOMPARE(views->sessions()[0].toMap().value("homeTeam").toString(), "Norrtuna HC");
        QCOMPARE(views->sessions()[0].toMap().value("awayTeam").toString(), "");
        QCOMPARE(views->sessions()[0].toMap().value("songs").toInt(), 12);
        QCOMPARE(views->sessions()[1].toMap().value("songs").toInt(), -1);
    }

    void planningPresses() {
        views->makeNext("1-20", "w", 3, "pause/skate");
        QVERIFY(gotCommand("MOVE 1-20 3 1"));
        views->makeNext("1-20", "x", 0, "pause/intro");
        QVERIFY(gotCommand("LOADBG 1-20 pause/intro AT 1"));
        views->makeNext("1-20", "n", 1, "pause/breathe"); // the cue already: nothing
        views->moveSong("1-20", 2, 3);
        QVERIFY(gotCommand("MOVE 1-20 2 3"));
        views->removeSong("1-20", 4);
        QVERIFY(gotCommand("CLEAR 1-20 4"));
        views->setAuto("1-20", false);
        QVERIFY(gotCommand("LANE SET 1-20 AUTO OFF"));
        QVERIFY(!views->sent.contains("MOVE 1-20 1 1"));
        views->newGame();
        QVERIFY(gotCommand("SESSION LOAD Saturday FRESH"));
    }

    // Requirements: DC-49
    void reshuffleIsOneShufflePerPadWithSongsWaiting() {
        views->sent.clear();
        views->reshuffle();
        // Break music has three waiting; Home goal none, and the horn is a sound effect
        QCOMPARE(views->sent, QStringList({"SHUFFLE 1-20"}));
        QVERIFY(gotCommand("SHUFFLE 1-20"));
    }

    void tracksPresses() {
        QVERIFY(views->add("1-20", "pause/breathe"));
        QVERIFY(gotCommand("LOADBG 1-20 pause/breathe"));
        QVERIFY(!views->add("1-20", "no/such-song"));
        QVERIFY(views->add("1-20", "https://open.spotify.com/album/x"));
        QVERIFY(gotCommand("LOADBG 1-20 spotify:track:t2"));
        QVERIFY(fake->commands().indexOf("LOADBG 1-20 spotify:track:t1") < fake->commands().indexOf("LOADBG 1-20 spotify:track:t2"));
        views->nudgeStart("1-20", "pause/breathe", 0.5);
        QVERIFY(gotCommand("START 1-20 pause/breathe 12500"));
        views->nudgeStart("1-20", "pause/organ", -0.5); // at 0 already: nothing
        QVERIFY(!views->sent.contains("START 1-20 pause/organ 0"));
        // Start = playhead: only for the song playing on that lane
        QCOMPARE(views->playhead("1-20", "pause/breathe"), -1.0);
        QVERIFY(views->playhead("1-60", "goals/rock-the-rink") >= 86.0);
        views->startAtPlayhead("1-60", "goals/rock-the-rink");
        QVERIFY(QTest::qWaitFor([&] { return fake->commands().filter(QRegularExpression("^START 1-60 goals/rock-the-rink 8\\d{4}$")).size() == 1; }, 2000));
    }

    // Requirements: DC-44, DC-45
    void previewAndEndPoints() {
        views->preview("1-20", "pause/organ");
        QVERIFY(gotCommand("PLAY 1-20 pause/organ PREVIEW"));
        // the end point moves by half a second; from the song's end when it has none; back at the end it is none
        views->nudgeEnd("1-20", "pause/breathe", -0.5);
        QVERIFY(gotCommand("ENDPOINT 1-20 pause/breathe 149500"));
        views->nudgeEnd("1-60", "goals/rock-the-rink", -0.5);
        QVERIFY(gotCommand("ENDPOINT 1-60 goals/rock-the-rink 197500"));
        views->nudgeEnd("1-60", "goals/rock-the-rink", 0.5); // at the end already: nothing
        QVERIFY(!views->sent.contains("ENDPOINT 1-60 goals/rock-the-rink NONE"));
        views->clearEnd("1-20", "pause/breathe");
        QVERIFY(gotCommand("ENDPOINT 1-20 pause/breathe NONE"));
        // End = playhead: only for the song playing on that lane
        views->endAtPlayhead("1-20", "pause/breathe");
        views->endAtPlayhead("1-60", "goals/rock-the-rink");
        QVERIFY(QTest::qWaitFor([&] { return fake->commands().filter(QRegularExpression("^ENDPOINT 1-60 goals/rock-the-rink 8\\d{4}$")).size() == 1; }, 2000));
        QVERIFY(fake->commands().filter(QRegularExpression("^ENDPOINT 1-20 pause/breathe \\d")).size() == 1);
        // a start point stays a second before the end point
        views->nudgeStart("1-20", "pause/breathe", 200);
        QVERIFY(gotCommand("START 1-20 pause/breathe 149000"));
    }

    // Requirements: DC-46, DC-48
    void teamsByHandAndTheGameOnOvr() {
        views->setTeams("Testby HC", "TBY", "Provstads IF", "");
        QVERIFY(gotCommand(R"(MATCH SET HOMENAME "Testby HC" HOMECODE TBY AWAYNAME "Provstads IF")"));
        QSignalSpy games(views, &RcpViews::gamesChanged);
        views->loadGames();
        QVERIFY(QTest::qWaitFor([&] { return views->games().size() == 1; }, 2000));
        const QVariantMap g = views->games()[0].toMap();
        QCOMPARE(g.value("home").toString(), "Testby HC");
        QVERIFY(!g.value("current").toBool());
        QCOMPARE(views->gamesNote(), "");
        views->chooseGame("1195846");
        QVERIFY(gotCommand("MATCH GAME 1195846"));
        views->setOvr(true);
        QVERIFY(gotCommand("MATCH OVR ON"));
        views->setOvr(false);
        QVERIFY(gotCommand("MATCH OVR OFF"));
        QCOMPARE(views->ovr().value("text").toString(), "No game chosen");
        fake->gamesRefused = true;
        views->loadGames();
        QVERIFY(QTest::qWaitFor([&] { return views->gamesNote().contains("built without OVR"); }, 2000));
        QVERIFY(views->games().isEmpty());
    }

    void sessionsPresses() {
        QSignalSpy taken(views, &RcpViews::nameTaken);
        views->sessionSave("Final 3", false);
        QVERIFY(taken.wait(2000));
        QCOMPARE(taken.first().first().toString(), "Final 3");
        views->sessionSave("Final 3", true);
        QVERIFY(gotCommand("SESSION SAVE \"Final 3\" OVERWRITE"));
        views->sessionSave("", false);
        QVERIFY(gotCommand("SESSION SAVE"));
        // music plays: it stops at once first, then the session loads
        views->sessionLoad("Final 3", true);
        QVERIFY(gotCommand("SESSION LOAD \"Final 3\" FRESH"));
        QVERIFY(fake->commands().indexOf("STOP 1-60 MIX 0") < fake->commands().indexOf("SESSION LOAD \"Final 3\" FRESH"));
        QVERIFY(fake->commands().contains("STOP 1-60 MIX 0"));
        views->sessionDelete("Final 3");
        QVERIFY(gotCommand("SESSION DELETE \"Final 3\""));
    }

    void spotifyAndScore() {
        QSignalSpy open(views, &RcpViews::openLogin);
        views->spotifyLogin();
        QVERIFY(open.wait(2000));
        QCOMPARE(open.first().first().toString(), "https://accounts.example/authorize?x=1");
        views->spotifyCode("http://127.0.0.1:8898/login?code=a&state=b");
        QVERIFY(gotCommand("STREAMING SPOTIFY CODE http://127.0.0.1:8898/login?code=a&state=b"));
        views->spotifyLogout();
        QVERIFY(gotCommand("STREAMING SPOTIFY LOGOUT"));
        views->changeScore("home", 1);
        QVERIFY(gotCommand("MATCH SET HOME 3"));
        views->changeScore("away", -1);
        QVERIFY(gotCommand("MATCH SET AWAY 0"));
        views->periodNext();
        QVERIFY(gotCommand("MATCH SET PERIOD 3"));
    }

    void gameTypes() {
        // shipped with the app
        QStringList files;
        for (const QVariant &v : types->shipped())
            files << v.toMap().value("file").toString();
        QCOMPARE(files, QStringList({"standard.json", "normal-match.json", "f10-poolspel.json"}));
        QCOMPARE(types->nowText(), "Saturday · 2 pads, 1 sound effect");
        QCOMPARE(types->now().size(), 3);
        // a preview first (GAMETYPE CHECK), then load once confirmed
        types->loadShipped("normal-match.json");
        QVERIFY(QTest::qWaitFor([&] { return types->preview().value("kind") == "preview"; }, 2000));
        QVERIFY(fake->commands().last().startsWith("GAMETYPE CHECK {"));
        QCOMPARE(types->preview().value("name").toString(), "Normal match");
        QCOMPARE(types->preview().value("gone").toList().size(), 1);
        QCOMPARE(types->preview().value("gone").toList()[0].toMap().value("name").toString(), "Home goal");
        QCOMPARE(types->preview().value("missing").toStringList(), QStringList({"Break music: pause/organ-loop"}));
        QVERIFY(!types->preview().value("after").toList().isEmpty());
        QVERIFY(!fake->commands().join("\n").contains("GAMETYPE LOAD"));
        types->confirm();
        QVERIFY(QTest::qWaitFor([&] { return types->preview().value("kind") == "done"; }, 2000));
        QCOMPARE(types->preview().value("missing").toStringList(), QStringList({"pause/organ-loop"}));
        types->cancel();
        QVERIFY(types->preview().isEmpty());
        // not a game type file
        QTemporaryDir tmp;
        QFile bad(tmp.filePath("bad.json"));
        QVERIFY(bad.open(QIODevice::WriteOnly) && bad.write("{nope") > 0);
        bad.close();
        types->loadFile(QUrl::fromLocalFile(bad.fileName()).toString());
        QCOMPARE(types->preview().value("kind").toString(), "error");
        QVERIFY(types->preview().value("error").toString().startsWith("Not a game type file"));
        // saved as a file: what GAMETYPE GET gives, to a folder by its name
        QSignalSpy saved(types, &RcpGameTypes::savedTo);
        types->save("Lördag", tmp.path());
        QVERIFY(saved.wait(2000));
        QVERIFY(gotCommand("GAMETYPE GET Lördag"));
        QCOMPARE(saved.first().first().toString(), tmp.filePath("lordag.json"));
        QFile out(tmp.filePath("lordag.json"));
        QVERIFY(out.open(QIODevice::ReadOnly));
        QCOMPARE(QJsonDocument::fromJson(out.readAll()).object().value("format").toString(), "rinkdj-game-type");
    }

    void theStandardOneAtOnceOnAnEmptyServer() {
        // with pads: through the preview
        types->loadStandard();
        QVERIFY(QTest::qWaitFor([&] { return types->preview().value("kind") == "preview"; }, 2000));
        types->cancel();
        // a server with no lanes: loaded at once, no preview
        fake->channels = QJsonDocument::fromJson(R"({"1":{"layers":{}},"2":{"layers":{}}})").object();
        fake->lines.clear();
        for (QTcpSocket *s : fake->sockets)
            s->write("101 LANE\r\n{\"layer\":\"1-60\",\"removed\":true}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return game->setupNote() == "No pads set up yet"; }, 2000));
        QCOMPARE(types->nowText(), "No pads yet: load a game type.");
        types->loadStandard();
        QVERIFY(gotCommand("GAMETYPE LOAD", 0) || QTest::qWaitFor([&] { return fake->commands().join("\n").contains("GAMETYPE LOAD {"); }, 2000));
        QVERIFY(!fake->commands().join("\n").contains("GAMETYPE CHECK"));
    }
};

QTEST_GUILESS_MAIN(TestRcpViews)
#include "tst_rcpviews.moc"
