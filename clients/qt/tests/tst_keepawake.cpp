// The display stays on while music plays or a game is on (#767, DC-193), against a fake server and a system that only counts.
#include "keepawake.h"
#include "ovcpclient.h"

#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTest>

class CountingLock : public AwakeLock {
public:
    int taken = 0, gone = 0;
    bool held = true;
    void take() override {
        ++taken;
        emit answered(held);
    }
    void letGo() override { ++gone; }
    bool on() const { return taken > gone; }
};

class TestKeepAwake : public QObject {
    Q_OBJECT
    static constexpr int Look = 20, After = 400;
    QTcpServer *server = nullptr;
    QPointer<QTcpSocket> sock;
    OvcpClient *client = nullptr;
    CountingLock *lock = nullptr; // keep's
    KeepAwake *keep = nullptr;
    QString state;

    void up(const QString &channels, const QString &match) {
        state = "{\"channels\":" + channels + ",\"match\":" + match + "}";
        client->setAddress(QString("127.0.0.1:%1").arg(server->serverPort()));
        client->start();
        QTRY_VERIFY(client->connected() && !client->state().isEmpty());
        keep->begin();
    }
    void match(const QString &m) { sock->write(("101 MATCHINFO\r\n" + m + "\r\n").toUtf8()); }

private slots:
    void init() {
        server = new QTcpServer;
        QVERIFY(server->listen(QHostAddress::LocalHost));
        connect(server, &QTcpServer::newConnection, this, [this] {
            sock = server->nextPendingConnection();
            connect(sock, &QTcpSocket::readyRead, this, [this] {
                while (sock && sock->canReadLine()) {
                    const QString line = QString::fromUtf8(sock->readLine()).trimmed(), cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
                    const QString out = name == "HELLO" ? "201 HELLO OK\r\n{\"access\":\"full\"}" : cmd == "SUBSCRIBE" ? "201 SUBSCRIBE OK\r\n" + state : "401 " + name + " ERROR";
                    sock->write(("RES " + line.section(' ', 1, 1) + " " + out + "\r\n").toUtf8());
                }
            });
        });
        client = new OvcpClient;
        client->setLate(30000);
        auto l = std::make_unique<CountingLock>();
        lock = l.get();
        keep = new KeepAwake(client, std::move(l), nullptr, Look, After);
    }
    void cleanup() {
        delete keep;
        delete client;
        delete server;
    }

    /// Requirements: DC-193.
    void aSongKeepsItAwakeForAsLongAsItSounds() {
        bool plays = false;
        keep->setSounds([&] { return plays; });
        up("{}", "{}");
        QTest::qWait(5 * Look);
        QVERIFY(!keep->holds() && !lock->on());
        plays = true;
        QTRY_VERIFY(lock->on());
        const int taken = lock->taken;
        QTest::qWait(After + 10 * Look);
        QVERIFY(lock->on());
        QCOMPARE(lock->taken, taken);
        plays = false;
        QTRY_VERIFY_WITH_TIMEOUT(!lock->on(), 5 * After);
    }

    /// Requirements: DC-193.
    void aGameKeepsItAwakeUntilItsClockHasStoodStill() {
        // left standing yesterday
        up("{}", R"({"running":false,"clock":"45:10"})");
        QTest::qWait(5 * Look);
        QVERIFY(!keep->holds());
        match(R"({"running":true,"clock":"00:00"})");
        QTRY_VERIFY(keep->holds());
        match(R"({"running":false,"clock":"05:00"})");
        QTest::qWait(After / 3);
        QVERIFY(lock->on()); // a stop in the game
        QTRY_VERIFY_WITH_TIMEOUT(!lock->on(), 5 * After);
        // a site that only tells the time of what happened last
        match(R"({"running":false,"clock":"07:30"})");
        QTRY_VERIFY(lock->on());
    }

    /// Requirements: DC-193.
    void theSystemIsAskedBeforeTheGame() {
        QSignalSpy said(keep, &KeepAwake::changed);
        lock->held = false;
        keep->begin();
        QTRY_VERIFY(keep->refused());
        QCOMPARE(said.size(), 1);
        QVERIFY(!lock->on() && !keep->holds()); // only asked
        // the box is gone, and this computer plays by itself
        lock->held = true;
        bool plays = true;
        keep->setSounds([&] { return plays; });
        QTRY_VERIFY(lock->on());
        QVERIFY(!keep->refused());
        plays = false;
        QTRY_VERIFY_WITH_TIMEOUT(!lock->on(), 5 * After);
    }
};

QTEST_GUILESS_MAIN(TestKeepAwake)
#include "tst_keepawake.moc"
