// The check before a game (#401, DC-179) against a fake server: what the engine says with CHECK, and what this desk adds.
#include "gamecheck.h"
#include "ovcpclient.h"

#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTest>

/// Answers as ovdj-engine does; `check` is its answer to CHECK, empty for an engine that has none.
class FakeCheck : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QPointer<QTcpSocket> sock;
    QStringList lines;
    QString check, test = "202 MIXER OK", access = "full", match = "{}";

    FakeCheck() {
        server.listen(QHostAddress::LocalHost);
        connect(&server, &QTcpServer::newConnection, this, [this] {
            sock = server.nextPendingConnection();
            connect(sock, &QTcpSocket::readyRead, this, [this] {
                while (sock && sock->canReadLine())
                    answer(QString::fromUtf8(sock->readLine()).trimmed());
            });
        });
    }
    ~FakeCheck() override {
        if (sock) {
            sock->disconnect(this);
            sock->abort();
        }
    }
    void push(const QString &t) { sock->write(t.toUtf8()); }
    void answer(const QString &line) {
        const QString res = "RES " + line.section(' ', 1, 1) + " ", cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
        lines << cmd;
        QString out;
        if (name == "HELLO")
            out = "201 HELLO OK\r\n{\"access\":\"" + access + "\"}";
        else if (cmd == "SUBSCRIBE")
            out = "201 SUBSCRIBE OK\r\n{\"channels\":{},\"match\":" + match + ",\"session\":{\"name\":null,\"modified\":false}}";
        else if (cmd == "CHECK")
            out = check.isEmpty() ? "400 ERROR\r\nCHECK" : "201 CHECK OK\r\n" + check;
        else if (name == "MIXER")
            out = test;
        else if (name == "CLS" || name == "SESSION" || name == "STREAMING" || name == "MEDIA")
            out = "200 " + name + " OK\r\n";
        else
            out = "401 " + name + " ERROR";
        push(res + out + "\r\n");
    }
    int asked() const { return int(lines.count("CHECK")); }
};

/// One line of CHECK, with more in it.
static QString line(const QString &what, const QString &is, const QString &says, const QString &more = {}) {
    return QString(R"({"check":"%1","is":"%2","says":[{"text":"%3"}]%4})").arg(what, is, says, more);
}
static QString answer(const QStringList &lines) { return R"({"is":"ok","checks":[)" + lines.join(',') + "]}"; }

static const QString Outputs = R"(,"outputs":[{"channel":1,"output":1,"bus":"Music","name":"Main loudspeakers","state":"ok","muted":false},)"
                               R"({"channel":1,"output":2,"bus":"Music","name":"Box office","state":"ok","muted":true},)"
                               R"({"channel":2,"output":1,"bus":null,"name":"Horn","state":"lost","muted":false},)"
                               R"({"channel":"PFL","output":1,"bus":null,"name":"Desks","state":"ok","muted":false,"network":true}])";

class TestGameCheck : public QObject {
    Q_OBJECT
    FakeCheck *fake = nullptr;
    OvcpClient *client = nullptr;
    GameCheck *check = nullptr;
    GameCheck::Desk desk;

    static QStringList ids(const QVariantList &rows) {
        QStringList all;
        for (const QVariant &r : rows)
            all << r.toMap().value("id").toString();
        return all;
    }
    static QVariantMap of(const QVariantList &rows, const QString &id) {
        for (const QVariant &r : rows)
            if (r.toMap().value("id") == id)
                return r.toMap();
        return {};
    }
    void up() {
        client->setAddress(QString("127.0.0.1:%1").arg(fake->server.serverPort()));
        client->start();
        QTRY_VERIFY(client->connected());
    }

private slots:
    void init() {
        fake = new FakeCheck;
        fake->check = answer({line("sound", "ok", "2 outputs answer", Outputs), line("songs", "ok", "46 songs", R"(,"missing":[])"), line("spotify", "off", "No song uses it")});
        client = new OvcpClient;
        client->setLate(30000); // the server is in this program too: when a busy computer holds it up, neither is dead (#632)
        check = new GameCheck(client);
        desk = {};
        check->setDesk([this] { return desk; });
    }
    void cleanup() {
        delete check;
        delete client;
        delete fake;
    }

    /// Requirements: DC-179.
    void allInOrderIsReady() {
        QVERIFY(!check->known() || check->is() == "bad"); // not asked yet
        up();
        QTRY_COMPARE(check->is(), "ok");
        QVERIFY(check->known());
        QCOMPARE(check->title(), "Ready for the game");
        // Requirements: DC-198. A party is no game (#920)
        check->setGame(false);
        QCOMPARE(check->title(), "Ready");
        QVERIFY(!check->note().contains("game"));
        check->setGame(true);
        QVERIFY(check->note().startsWith("Checked at "));
        QVERIFY(check->trouble().isEmpty());
        // what is not used comes last
        QCOMPARE(ids(check->fine()), (QStringList{"sound", "songs", "spotify", "deck", "midi", "shuttle", "mic"}));
        QCOMPARE(of(check->fine(), "deck")["is"].toString(), "off");
        QCOMPARE(of(check->fine(), "sound")["says"].toString(), "2 outputs answer. Listen once: press Test sound.");
    }

    /// Requirements: DC-179.
    void whatMattersComesFirst() {
        desk.controls = {QVariantMap{{"kind", "deck"}, {"on", true}, {"there", false}}, QVariantMap{{"kind", "midi"}, {"on", false}, {"there", false}}, QVariantMap{{"kind", "shuttle"}, {"on", true}, {"there", true}}};
        const QString gone = R"(,"missing":[{"lane":"1-40","name":"Penalty","clip":"pen/two-minutes","of":1,"silent":true,"why":"file"},{"lane":"1-10","name":"Intermission","clip":"int/zone","of":9,"silent":false,"why":"unmatched"}])";
        fake->check = answer({line("ovr", "warn", "No game is chosen."), line("songs", "bad", "2 of 46 songs are not found.", gone), line("engine", "ok", "It answers")});
        up();
        QTRY_COMPARE(check->is(), "bad");
        QCOMPARE(ids(check->trouble()), (QStringList{"songs", "ovr", "deck"}));
        QCOMPARE(check->title(), "3 things to look at");
        QCOMPARE(check->brief(), "2 songs are not found · No game in OVR · No Stream Deck");
        QVERIFY(check->note().endsWith("The first one matters for the game; you can do without the rest."));
        QCOMPARE(of(check->fine(), "midi")["is"].toString(), "off"); // switched off is not wanted
        QCOMPARE(of(check->fine(), "shuttle")["is"].toString(), "ok");
        const QVariantList songs = check->missing();
        QCOMPARE(songs.size(), 2);
        QCOMPARE(songs[0].toMap()["title"].toString(), "two-minutes");
        QCOMPARE(songs[0].toMap()["where"].toString(), "Penalty · its only song");
        QCOMPARE(songs[0].toMap()["why"].toString(), "The file is not in the music folder: pen/two-minutes");
        QCOMPARE(songs[1].toMap()["where"].toString(), "Intermission · 1 of 9 songs");
        QVERIFY(songs[1].toMap()["why"].toString().contains("another venue"));
        // plugged in: told at once, without the engine
        desk.controls[0] = QVariantMap{{"kind", "deck"}, {"on", true}, {"there", true}};
        check->retell();
        QCOMPARE(check->title(), "2 things to look at");
    }

    /// Requirements: DC-179 (#906).
    void aShortcutWithoutASongIsToLookAt() {
        up();
        const auto tell = [&](const QString &more) {
            fake->check = answer({line("songs", "warn", "x", more)});
            check->again();
        };
        const auto brief = [&] { return check->trouble().value(0).toMap().value("brief").toString(); };
        tell(R"(,"songs":9,"missing":[],"empty":[{"lane":"1-40","name":"Penalty"}])");
        QTRY_COMPARE(brief(), "1 shortcut has no song");
        tell(R"(,"songs":9,"missing":[],"empty":[{"lane":"1-40"},{"lane":"1-50"}])");
        QTRY_COMPARE(brief(), "2 shortcuts have no song");
        tell(R"(,"songs":0,"missing":[],"empty":[{"lane":"1-40"},{"lane":"1-50"}])");
        QTRY_COMPARE(brief(), "No songs yet");
        tell(R"(,"songs":9,"missing":[{"clip":"a"}],"empty":[{"lane":"1-40"}])");
        QTRY_COMPARE(brief(), "1 song is not found");
    }

    /// Requirements: DC-179.
    void theMicrophoneCountsWhenAnnounceUsesIt() {
        up();
        QTRY_COMPARE(check->is(), "ok");
        const auto is = [&](const QString &state, const QString &error = {}) {
            desk.mic = state;
            desk.micError = error;
            check->retell();
            return of(check->fine() + check->trouble(), "mic")["is"].toString();
        };
        QCOMPARE(is(""), "off");
        QCOMPARE(is("ready"), "ok");
        QCOMPARE(is("connecting"), "wait");
        QCOMPARE(check->title(), "Checking …");
        QCOMPARE(is("failed", "The microphone is gone."), "warn");
        QCOMPARE(check->note().section(". ", 1), "The game works without it.");
    }

    /// Requirements: DC-193.
    void aComputerThatMayGoToSleepIsSaid() {
        up();
        QTRY_COMPARE(check->is(), "ok");
        QVERIFY(of(check->fine(), "awake").isEmpty()); // else there is nothing to say of it
        desk.sleeps = true;
        check->retell();
        QCOMPARE(ids(check->trouble()), QStringList{"awake"});
        QCOMPARE(check->brief(), "The computer may go to sleep");
    }

    /// Requirements: DC-179.
    void whatOnlyTheEngineKnowsIsNotGuessed() {
        up();
        QTRY_COMPARE(check->is(), "ok");
        client->stop();
        QTRY_VERIFY(!client->connected());
        QCOMPARE(check->is(), "bad");
        QCOMPARE(check->title(), "OV DJ Engine does not answer");
        QCOMPARE(ids(check->trouble()), QStringList{"engine"});
        for (const char *id : {"sound", "songs", "spotify", "ovr", "automations"})
            QCOMPARE(of(check->fine(), id)["is"].toString(), "unknown");
        QVERIFY(check->arena().isEmpty() && check->missing().isEmpty());
    }

    /// Requirements: DC-179.
    void anEngineWithoutItShowsNothing() {
        fake->check.clear();
        up();
        QTRY_COMPARE(fake->asked(), 1);
        QTRY_VERIFY(!check->known());
        QCOMPARE(check->is(), "wait");
    }

    /// Requirements: DC-179.
    void itFollowsWhileItIsSeenAndASessionAlways() {
        up();
        QTRY_COMPARE(fake->asked(), 1);
        fake->push("101 OUTPUT\r\n{\"channel\":1,\"output\":\"lost\"}\r\n");
        QTest::qWait(GameCheck::SoonMs + 200);
        QCOMPARE(fake->asked(), 1);
        fake->push("101 SESSION\r\n{\"name\":\"Derby\",\"modified\":false}\r\n");
        QTRY_COMPARE(fake->asked(), 2);
        check->setWatched(true);
        QTRY_COMPARE(fake->asked(), 3);
        // many at once are one question
        for (int i = 0; i < 5; ++i)
            fake->push("101 OUTPUT\r\n{\"channel\":1,\"output\":\"lost\"}\r\n");
        QTRY_COMPARE(fake->asked(), 4);
        QTest::qWait(GameCheck::SoonMs + 200);
        QCOMPARE(fake->asked(), 4);
    }

    /// Requirements: DC-179.
    void theGameGoesOn() {
        // left standing yesterday
        fake->match = R"({"running":false,"clock":"45:10","period":"3"})";
        up();
        QTRY_COMPARE(check->is(), "ok");
        QVERIFY(!check->playing());
        fake->push("101 MATCHINFO\r\n{\"running\":true,\"clock\":\"00:00\"}\r\n");
        QTRY_VERIFY(check->playing());
        fake->push("101 MATCHINFO\r\n{\"running\":false,\"clock\":\"12:40\"}\r\n");
        QTest::qWait(50);
        QVERIFY(check->playing()); // a stop in the game
        fake->push("101 MATCHINFO\r\n{\"running\":false,\"clock\":null}\r\n");
        QTRY_VERIFY(!check->playing()); // another game
        fake->push("101 MATCHINFO\r\n{\"running\":false,\"clock\":\"02:30\"}\r\n");
        QTRY_VERIFY(check->playing()); // OVR tells the time of the last event only
    }

    /// Requirements: DC-192 (#823): closed, until there is something new to look at, or another game or session.
    void theCardIsClosedUntilSomethingNew() {
        const auto songs = [](const QString &is, const QStringList &clips) {
            QStringList m;
            for (const QString &c : clips)
                m << "{\"clip\":\"" + c + "\"}";
            return line("songs", is, "songs", ",\"missing\":[" + m.join(',') + "]");
        };
        const QString spotify = line("spotify", "warn", "out");
        const auto again = [&](const QStringList &lines) {
            fake->check = answer(lines);
            const int before = fake->asked();
            check->again();
            QTRY_COMPARE(fake->asked(), before + 1);
            QTest::qWait(50);
        };
        up();
        QTRY_COMPARE(check->is(), "ok");
        QVERIFY(!check->closed());
        check->close();
        again({line("engine", "ok", "x")});
        QVERIFY(check->closed()); // nothing new
        again({songs("warn", {"a"}), spotify});
        QVERIFY(!check->closed());
        check->close();
        again({songs("warn", {"a"}), spotify});
        QVERIFY(check->closed());
        again({songs("warn", {"a", "b"}), spotify});
        QVERIFY(!check->closed()); // another song
        check->close();
        again({songs("bad", {"a", "b"}), spotify});
        QVERIFY(!check->closed()); // it is worse now
        check->close();
        again({line("songs", "bad", "songs", R"(,"songs":9,"missing":[{"clip":"a"}],"empty":[{"lane":"1-40","name":"Penalty"}])"), spotify});
        QVERIFY(!check->closed()); // a shortcut has no song any more (#906)
        check->close();
        again({spotify});
        QVERIFY(check->closed()); // some of it was mended
        again({songs("bad", {"a", "b"}), spotify});
        QVERIFY(!check->closed()); // and is back
        // this desk's own part
        check->close();
        desk.controls = {QVariantMap{{"kind", "deck"}, {"on", true}, {"there", false}}};
        check->retell();
        QVERIFY(!check->closed());
        // another game or session; a session that is only changed is none
        check->close();
        fake->push("101 SESSION\r\n{\"name\":\"Derby\",\"modified\":true}\r\n");
        QTest::qWait(50);
        QVERIFY(check->closed());
        fake->push("101 STATE\r\n{\"channels\":{},\"match\":{}}\r\n");
        QTRY_VERIFY(!check->closed());
        check->close();
        fake->push("101 MATCHGAME\r\n{\"game\":\"2\"}\r\n");
        QTRY_VERIFY(!check->closed());
    }

    /// Requirements: DC-180.
    void aTestSoundOnOneOutput() {
        up();
        QTRY_COMPARE(check->arena().size(), 3);
        const auto row = [&](int i) { return check->arena()[i].toMap(); };
        QCOMPARE(row(0)["says"].toString(), "It answers");
        QCOMPARE(row(1)["says"].toString(), "Muted here: the test is heard anyway");
        QCOMPARE(row(2)["bus"].toString(), "Bus 2");
        QVERIFY(row(0)["can"].toBool() && row(1)["can"].toBool() && !row(2)["can"].toBool());
        QCOMPARE(check->headphones().size(), 1);
        QVERIFY(!fake->lines.filter("TEST").size()); // only at a press
        check->test(row(1)["key"].toString());
        QTRY_COMPARE(check->testing(), "1 OUTPUT 2");
        QVERIFY(fake->lines.contains("MIXER 1 OUTPUT 2 TEST"));
        QTRY_COMPARE_WITH_TIMEOUT(check->testing(), "", GameCheck::ToneMs + 1000);
        check->test(check->headphones()[0].toMap()["key"].toString());
        QTRY_VERIFY(fake->lines.contains("MIXER PFL OUTPUT 1 TEST"));
        // music plays
        fake->test = "403 MIXER ERROR";
        QSignalSpy said(check, &GameCheck::toast);
        check->test("1 OUTPUT 1");
        QTRY_COMPARE(said.size(), 1);
        QCOMPARE(said[0][0].toString(), "Not while music plays: stop it first.");
    }
};

QTEST_GUILESS_MAIN(TestGameCheck)
#include "tst_gamecheck.moc"
