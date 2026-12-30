// A box's output level (#736, DC-LEVEL) against a fake engine.
#include "kitlevel.h"
#include "ovcpclient.h"

#include <QPointer>
#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTest>

class TestKitLevel : public QObject {
    Q_OBJECT
    QTcpServer *server = nullptr;
    QPointer<QTcpSocket> sock;
    QStringList asked;
    QString state, access, answer;
    OvcpClient *client = nullptr;
    KitLevel *level = nullptr;

    void start(const QString &has, const QString &may = "full") {
        state = has;
        access = may;
        client->setAddress(QString("127.0.0.1:%1").arg(server->serverPort()));
        client->start();
        QTRY_VERIFY(client->state().contains("channels"));
        QTRY_COMPARE(client->access(), may);
    }

private slots:
    void init() {
        asked.clear();
        answer = "202 OUTPUTLEVEL OK";
        server = new QTcpServer;
        server->listen(QHostAddress::LocalHost);
        connect(server, &QTcpServer::newConnection, this, [this] {
            sock = server->nextPendingConnection();
            connect(sock, &QTcpSocket::readyRead, this, [this] {
                while (sock && sock->canReadLine()) {
                    const QString line = QString::fromUtf8(sock->readLine()).trimmed(), cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
                    QString out = "202 " + name + " OK";
                    if (name == "HELLO")
                        out = QString("201 HELLO OK\r\n{\"access\":\"%1\"}").arg(access);
                    else if (cmd == "SUBSCRIBE")
                        out = QString("201 SUBSCRIBE OK\r\n{\"channels\":{},\"outputlevel\":%1}").arg(state);
                    else if (name == "OUTPUTLEVEL") {
                        asked << cmd;
                        out = answer;
                    } else if (name == "CLS" || name == "SESSION" || name == "STREAMING" || name == "MEDIA")
                        out = "200 " + name + " OK\r\n";
                    sock->write(("RES " + line.section(' ', 1, 1) + " " + out + "\r\n").toUtf8());
                }
            });
        });
        client = new OvcpClient;
        level = new KitLevel(client);
    }
    void cleanup() {
        delete std::exchange(level, nullptr);
        delete std::exchange(client, nullptr);
        if (sock)
            sock->disconnect(this);
        delete std::exchange(server, nullptr);
    }

    void onlyWithABoxAndADeviceThatMay_data() {
        QTest::addColumn<QString>("state");
        QTest::addColumn<QString>("access");
        QTest::addColumn<bool>("on");
        QTest::newRow("a box") << R"({"level":"line-10"})" << "full" << true;
        QTest::newRow("a device that looks only") << R"({"level":"line-10"})" << "readonly" << false;
        QTest::newRow("a laptop") << "null" << "full" << false;
    }
    void onlyWithABoxAndADeviceThatMay() {
        QFETCH(QString, state);
        QFETCH(QString, access);
        QFETCH(bool, on);
        start(state, access);
        QCOMPARE(level->on(), on);
    }
    void itIsAskedForAndTold() {
        start(R"({"level":"line-10"})");
        level->set("line-10"); // it is that
        level->set("headphones");
        QVERIFY(level->busy());
        level->set("mic"); // one at a time
        QTRY_VERIFY(!level->busy());
        QCOMPARE(asked, QStringList{"OUTPUTLEVEL HEADPHONES"});
        QCOMPARE(level->level(), "line-10"); // until the engine says so
        sock->write("101 OUTPUTLEVEL\r\n{\"seq\":1,\"rev\":1,\"level\":\"headphones\"}\r\n");
        QTRY_COMPARE(level->level(), "headphones");
    }
    void aCardThatDoesNotTakeIt() {
        start(R"({"level":"mic"})");
        answer = "500 OUTPUTLEVEL FAILED";
        QSignalSpy failed(level, &KitLevel::failed), toast(level, &KitLevel::toast);
        level->set("line+4");
        QTRY_COMPARE(failed.count(), 1);
        QCOMPARE(toast.count(), 1);
        QCOMPARE(level->level(), "mic");
        QVERIFY(!level->busy());
    }
};

QTEST_GUILESS_MAIN(TestKitLevel)
#include "tst_kitlevel.moc"
