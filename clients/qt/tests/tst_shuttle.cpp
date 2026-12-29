// A Contour ShuttlePRO v2 (#384), by the reports it sends: what they say, what its buttons do, and that the wheel and the ring
// are heard in the headphones and nowhere else, against a fake OVCP server.
#include "ovcpclient.h"
#include "ovcpgame.h"
#include "control.h"
#include "shuttle.h"

#include <QJsonDocument>
#include <QSettings>
#include <QSignalSpy>
#include <QStandardPaths>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

// invented names only
static const char *State = R"({"seq":0,"rev":1,"channels":{"1":{"duck":1.0,"layers":{
   "60":{"name":"Home goal","foreground":null,"suspended":null,"background":{"clip":"goals/rock-the-rink","length":60000},"waiting":[],"played":[]}}}},
 "pfl":{"mastervolume":1.0,"blend":0.0,"lanes":[],"channels":[],"player":{"foreground":null},"output":{"state":"%1"}},
 "match":{"connected":false,"events":[]},"session":{"name":"Saturday","modified":false}})";

/// Answers what the client asks at the start, and 202 to the rest, when it is told to.
struct FakeServer {
    QTcpServer server;
    QObject here;
    QTcpSocket *peer = nullptr;
    QStringList got;
    QString phones = "ok";
    bool answers = true;
    QStringList waiting;
    FakeServer() {
        QObject::connect(&server, &QTcpServer::newConnection, &here, [this] {
            peer = server.nextPendingConnection();
            QObject::connect(peer, &QTcpSocket::readyRead, &here, [this] {
                while (peer->canReadLine())
                    take(QString::fromUtf8(peer->readLine()).trimmed());
            });
        });
        server.listen(QHostAddress::LocalHost);
    }
    void take(const QString &line) {
        const QString res = "RES " + line.section(' ', 1, 1) + " ", cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
        const QString state = QString::fromUtf8(QJsonDocument::fromJson(QString(State).arg(phones).toUtf8()).toJson(QJsonDocument::Compact));
        if (name == "HELLO")
            say(res + "201 HELLO OK\r\n{\"server\":\"OV DJ 0.1\",\"protocol\":\"0.1\",\"access\":\"full\",\"sound\":5271}\r\n");
        else if (name == "SUBSCRIBE" || name == "INFO")
            say(res + "201 " + name + " OK\r\n" + state + "\r\n");
        else if (name == "PING")
            say(res + "201 PING OK\r\nPONG\r\n");
        else if (name == "PLAY" || name == "STOP") {
            got << cmd;
            if (answers)
                say(res + "202 " + name + " OK\r\n");
            else
                waiting << res + "202 " + name + " OK\r\n";
        } else
            say(res + "200 " + name + " OK\r\n\r\n");
    }
    void say(const QString &s) { peer->write(s.toUtf8()); }
};

static QByteArray report(int ring, int jog, unsigned buttons = 0) {
    return QByteArray(1, char(ring)) + char(jog) + char(0) + char(buttons & 0xff) + char(buttons >> 8);
}
static unsigned bit(int button) { return 1u << (button - 1); }

class TstShuttle : public QObject {
    Q_OBJECT
    QTemporaryDir m_home;
    /// The app's parts around a wheel in memory.
    struct Desk {
        FakeServer server;
        Control settings;
        OvcpClient client;
        OvcpGame game{&client};
        Shuttle shuttle{&game, &settings};
        FakeShuttle *fake = nullptr;
        explicit Desk(const QString &phones = "ok") {
            server.phones = phones;
            client.setLate(30000); // the server is in this program too: when a busy computer holds it up, neither is dead (#632)
            shuttle.setFactory([this] { return fake = new FakeShuttle; });
            shuttle.setEnabled(true);
            client.setAddress(QString("127.0.0.1:%1").arg(server.server.serverPort()));
            client.start();
        }
        bool ready() { return QTest::qWaitFor([this] { return game.up(); }, 5000); }
    };

private slots:
    void initTestCase() {
        QStandardPaths::setTestModeEnabled(true);
        QSettings::setPath(QSettings::NativeFormat, QSettings::UserScope, m_home.path());
        QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, m_home.path());
    }

    // DC-134
    void readsTheReports() {
        ShuttleState s;
        // the first only tells where the jog is
        ShuttleState::Change c = s.take(QByteArray::fromHex("0005000000"));
        QCOMPARE(c.jog, 0);
        QVERIFY(c.down.isEmpty());
        QCOMPARE(s.take(QByteArray::fromHex("0006000000")).jog, 1);
        QCOMPARE(s.take(QByteArray::fromHex("0004000000")).jog, -2);
        // round the end of the counter, both ways
        QCOMPARE(s.take(QByteArray::fromHex("00ff000000")).jog, -5);
        QCOMPARE(s.take(QByteArray::fromHex("0001000000")).jog, 2);
        // the ring, signed
        QCOMPARE(s.take(QByteArray::fromHex("0701000000")).shuttle, 7);
        QCOMPARE(s.take(QByteArray::fromHex("f901000000")).shuttle, -7);
        QCOMPARE(s.take(QByteArray::fromHex("0001000000")).shuttle, 0);
        // the buttons: 1 is the lowest bit, 15 in the second byte; two at once
        c = s.take(QByteArray::fromHex("0001000140"));
        QCOMPARE(c.down, (QList<int>{1, 15}));
        c = s.take(QByteArray::fromHex("0001000040"));
        QCOMPARE(c.up, QList<int>{1});
        QVERIFY(c.down.isEmpty());
        // what is no button, and half a report
        QVERIFY(s.take(QByteArray::fromHex("00010000c0")).down.isEmpty());
        c = s.take(QByteArray::fromHex("0309"));
        QCOMPARE(c.shuttle, 0);
        QCOMPARE(c.jog, 0);
    }

    // DC-135
    void theRingHasSevenSpeedsEachWay() {
        QCOMPARE(Shuttle::speed(0), 0.0);
        QCOMPARE(Shuttle::speed(3), 1.0);
        for (int i = 1; i <= 7; ++i) {
            QVERIFY(Shuttle::speed(i) > Shuttle::speed(i - 1));
            QCOMPARE(Shuttle::speed(-i), -Shuttle::speed(i));
        }
    }

    // DC-135: steps that wait for the next telling are for the song they were turned on, and not for the one a button goes to
    void aButtonComesAfterTheWheelsSteps() {
        Desk d;
        QVERIFY(d.ready());
        QStringList order;
        connect(&d.shuttle, &Shuttle::jogged, &d.shuttle, [&](int n) { order << QString::number(n); });
        connect(&d.shuttle, &Shuttle::pressed, &d.shuttle, [&](const QString &fn) { order << fn; });
        d.fake->say(report(0, 0));
        d.fake->say(report(0, 1));
        d.fake->say(report(0, 20));
        d.fake->say(report(0, 20, bit(15)));
        d.fake->say(report(0, 20));
        d.fake->say(report(0, 25));
        QCOMPARE(order, QStringList({"1", "19", "next"}));
        QTRY_COMPARE(order, QStringList({"1", "19", "next", "5"}));
    }

    // DC-135
    void theJogTellsItsStepsTogether() {
        Desk d;
        QSignalSpy jogged(&d.shuttle, &Shuttle::jogged), rested(&d.shuttle, &Shuttle::rested);
        d.fake->say(report(0, 10));
        QCOMPARE(jogged.size(), 0);
        for (int i = 11; i <= 20; ++i)
            d.fake->say(report(0, i));
        QCOMPARE(jogged.size(), 1); // the first at once
        QCOMPARE(jogged[0][0].toInt(), 1);
        QTRY_COMPARE(jogged.size(), 2);
        QCOMPARE(jogged[1][0].toInt(), 9);
        QTRY_COMPARE(rested.size(), 1);
        // moved by a hand that turns the ring: nothing
        d.fake->say(report(2, 20));
        d.fake->say(report(2, 21));
        QTest::qWait(Shuttle::JogMs * 2);
        QCOMPARE(jogged.size(), 2);
    }

    // DC-135
    void theRingWindsUntilItIsLetGo() {
        Desk d;
        QSignalSpy rolled(&d.shuttle, &Shuttle::rolled);
        d.fake->say(report(-5, 0));
        QCOMPARE(d.shuttle.position(), -5);
        QTest::qWait(500);
        d.fake->say(report(0, 0));
        double sec = 0;
        for (const auto &r : rolled)
            sec += r[0].toDouble();
        QVERIFY2(sec < -1.9 && sec > -4, qPrintable(QString::number(sec))); // 0.5 s at 4 times, on a busy computer a little more
        const int n = int(rolled.size());
        QTest::qWait(Shuttle::RollMs * 2);
        QCOMPARE(rolled.size(), n);
        // pulled out while it is turned
        d.fake->say(report(4, 0));
        d.fake->plug(false);
        QCOMPARE(d.shuttle.position(), 0);
        QVERIFY(!d.shuttle.plugged());
    }

    // DC-135
    void itIsHeardInTheHeadphonesOnly() {
        Desk d;
        QVERIFY(d.ready());
        QSignalSpy answered(&d.client, &OvcpClient::received);
        d.shuttle.hear("goals/rock-the-rink", 12.34, "1-60");
        QTRY_COMPARE(d.server.got, QStringList{"PLAY PFL goals/rock-the-rink SEEK 12340 LENGTH 140 LANE 1-60"});
        QTRY_VERIFY(std::any_of(answered.cbegin(), answered.cend(), [](const QVariantList &a) { return a[0].value<OvcpMessage>().head.contains("PLAY"); }));
        // one is asked for at a time, and then the newest
        d.server.got.clear();
        d.server.answers = false;
        for (int i = 1; i <= 5; ++i)
            d.shuttle.hear("goals/rock-the-rink", i);
        QTRY_COMPARE(d.server.got.size(), 1);
        QTest::qWait(100);
        QCOMPARE(d.server.got.size(), 1);
        d.server.answers = true;
        d.server.say(d.server.waiting.takeFirst());
        QTRY_COMPARE(d.server.got.size(), 2);
        QCOMPARE(d.server.got[1], QString("PLAY PFL goals/rock-the-rink SEEK 5000 LENGTH 140"));
        // a Spotify song's line moves, unheard
        d.server.got.clear();
        d.shuttle.hear("spotify:track:abc", 3);
        QTest::qWait(100);
        QVERIFY(d.server.got.isEmpty());
        for (const QString &c : d.game.sent)
            QVERIFY2(c.startsWith("PLAY PFL ") || c == "STOP PFL", qPrintable(c));
    }

    // DC-135
    void atItsOwnSpeedTheSongPlaysOnUntilTheRingIsLetGo() {
        Desk d;
        QVERIFY(d.ready());
        connect(&d.shuttle, &Shuttle::rolled, &d.shuttle, [&, at = 10.0](double sec) mutable { d.shuttle.hear("goals/rock-the-rink", at += sec); });
        d.fake->say(report(3, 0));
        QTest::qWait(600);
        d.fake->say(report(0, 0));
        QTRY_COMPARE(d.server.got.size(), 2);
        QVERIFY(d.server.got[0].endsWith(" LENGTH 86400000"));
        QCOMPARE(d.server.got[1], QString("STOP PFL"));
    }

    // DC-135
    void withoutHeadphonesNothingIsSentAndItIsSaidOnce() {
        Desk d("off");
        QVERIFY(d.ready());
        QSignalSpy toast(&d.shuttle, &Shuttle::toast);
        for (int i = 0; i < 4; ++i)
            d.shuttle.hear("goals/rock-the-rink", i);
        QTest::qWait(100);
        QVERIFY(d.server.got.isEmpty());
        QCOMPARE(toast.size(), 1);
    }

    // DC-136
    void aButtonIsLearned() {
        Desk d;
        QVERIFY(d.ready());
        QSignalSpy pressed(&d.shuttle, &Shuttle::pressed);
        d.fake->say(report(0, 0, bit(12)));
        d.fake->say(report(0, 0));
        QCOMPARE(pressed.size(), 1); // from the start
        QCOMPARE(pressed[0][0].toString(), QString("play"));
        d.shuttle.learn("play");
        d.fake->say(report(0, 0, bit(15)));
        QCOMPARE(d.shuttle.learning(), QString());
        QCOMPARE(pressed.size(), 1); // the press that teaches it does nothing else
        d.fake->say(report(0, 0));
        d.fake->say(report(0, 0, bit(15)));
        d.fake->say(report(0, 0));
        QCOMPARE(pressed.size(), 2);
        QCOMPARE(pressed[1][0].toString(), QString("play"));
        // 15 was "next", which has none now; kept
        const QJsonObject kept = Control(d.settings.json()).buttons().value();
        QCOMPARE(kept["play"].toInt(), 15);
        QVERIFY(!kept.contains("next"));
        // a shortcut plays its lane
        d.shuttle.learn("pad:Home goal");
        d.fake->say(report(0, 0, bit(7)));
        d.fake->say(report(0, 0));
        d.server.got.clear();
        d.fake->say(report(0, 0, bit(7)));
        QTRY_VERIFY(d.server.got.value(0).startsWith("PLAY 1-60"));
        d.shuttle.reset();
        QCOMPARE(Control(d.settings.json()).buttons().value(), Shuttle::defaults());
    }

    // DC-136
    void whatIsNotUnderstoodIsLeftOut() {
        const QJsonObject o = Shuttle::cleaned({{"play", 3}, {"stop", 3}, {"in", 16}, {"out", 0}, {"dance", 4}, {"pad:Penalty", 0}});
        QCOMPARE(o.size(), 2);
        QCOMPARE(o["play"].toInt(), 3);
        QVERIFY(o.contains("pad:Penalty"));
        QCOMPARE(Shuttle::cleaned(Shuttle::defaults()), Shuttle::defaults());
    }
};

QTEST_MAIN(TstShuttle)
#include "tst_shuttle.moc"
