// Another device is let in from Setup (#764, DC-191) against a fake engine: the two codes, a new one in time, who came, and an engine without.
#include "letin.h"
#include "ovcpclient.h"

#include <QPointer>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTest>

class FakeBox : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QPointer<QTcpSocket> sock;
    QStringList lines;
    bool box = true, venue = false, roles = true;
    int seconds = 300, links = 0;

    FakeBox() {
        server.listen(QHostAddress::LocalHost);
        connect(&server, &QTcpServer::newConnection, this, [this] {
            sock = server.nextPendingConnection();
            connect(sock, &QTcpSocket::readyRead, this, [this] {
                while (sock && sock->canReadLine()) {
                    const QString line = QString::fromUtf8(sock->readLine()).trimmed(), cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
                    lines << cmd;
                    QString out = "202 " + name + " OK";
                    if (name == "HELLO")
                        out = "201 HELLO OK\r\n{\"access\":\"full\"" + QString(roles ? ",\"role\":\"admin\"" : "") + "}";
                    else if (cmd == "SUBSCRIBE")
                        out = "201 SUBSCRIBE OK\r\n{\"channels\":{}}";
                    else if (cmd == "PAIR" || (roles && cmd.startsWith("PAIR ROLE ")))
                        out = "201 PAIR OK\r\n{\"pin\":\"482913\",\"seconds\":300}";
                    else if (cmd.startsWith("PAIR LINK"))
                        out = box ? QString("201 PAIR OK\r\n{\"code\":\"X\",\"url\":\"%3/P/X\",\"seconds\":%1,\"qr\":[\"1%2\",\"01\"]}").arg(seconds).arg(++links % 2).arg(venue ? "HTTPS://192.168.7.31" : "HTTP://OVDJ.LOCAL") : "501 PAIR FAILED";
                    else if (cmd == "NETWORK")
                        out = !box ? "501 NETWORK FAILED" : venue ? "201 NETWORK OK\r\n{\"wifi\":\"venue\",\"own\":\"OV DJ\",\"venue\":\"Norrvik\",\"qr\":null}" : "201 NETWORK OK\r\n{\"wifi\":\"own\",\"own\":\"OV DJ\",\"venue\":\"Norrvik\",\"qr\":[\"11\",\"10\"]}";
                    else if (name == "CLS" || name == "SESSION" || name == "STREAMING" || name == "MEDIA")
                        out = "200 " + name + " OK\r\n";
                    sock->write(("RES " + line.section(' ', 1, 1) + " " + out + "\r\n").toUtf8());
                }
            });
        });
    }
    ~FakeBox() override {
        if (sock) {
            sock->disconnect(this);
            sock->abort();
        }
    }
    void push(const QByteArray &event) { sock->write("101 " + event + "\r\n"); }
};

class TestLetIn : public QObject {
    Q_OBJECT
    FakeBox *box = nullptr;
    OvcpClient *client = nullptr;
    LetIn *let = nullptr;

    QVariant get(const char *name) const { return let->property(name); }
    QString code() const { return get("link").toMap().value("qr").toStringList().value(0); }

private slots:
    void init() {
        box = new FakeBox;
        client = new OvcpClient;
        client->setLate(30000);
        client->setName("letin-test");
        client->setAddress(QString("127.0.0.1:%1").arg(box->server.serverPort()));
        let = new LetIn(client);
        client->start();
        QTRY_VERIFY(client->connected() && client->access() == "full");
    }
    void cleanup() {
        delete let;
        delete client;
        delete box;
    }

    /// Requirements: DC-191.
    void theCodesAreAskedForWhenTheyAreShown() {
        QVERIFY(box->lines.filter("PAIR").isEmpty());
        let->show();
        QTRY_COMPARE(code(), "11");
        QCOMPARE(get("link").toMap().value("minutes").toInt(), 5);
        QTRY_COMPARE(get("wifi").toMap().value("qr").toStringList(), QStringList({"11", "10"}));
        QCOMPARE(get("wifi").toMap().value("name").toString(), "OV DJ");
        QCOMPARE(get("wifi").toMap().value("venue").toString(), "");
        QTRY_COMPARE(client->pin().value("pin").toString(), "482913");
        // the code and the PIN are for the role that is chosen (#846)
        QVERIFY(box->lines.contains("PAIR LINK ROLE VOLUNTEER") && box->lines.contains("PAIR ROLE VOLUNTEER"));
        QCOMPARE(let->roles().size(), 3);
        QVERIFY(let->says().endsWith("Let in for 6 hours."));
        let->setProperty("role", "dj");
        QVERIFY(client->pin().isEmpty());
        QTRY_COMPARE(code(), "10");
        QCOMPARE(box->lines.last(), "PAIR LINK ROLE DJ");
        QVERIFY(box->lines.contains("PAIR ROLE DJ"));
        QVERIFY(let->says().endsWith("devices."));
        let->hide();
        QVERIFY(!get("open").toBool() && get("role") == "volunteer" && code().isEmpty() && client->pin().isEmpty());
    }

    // Requirements: DC-196. `PAIR ROLE` is a wrong PIN to an engine from before the roles, which closes the way in after five.
    void anOlderEngineIsNeverSentARole() {
        delete let;
        delete client;
        box->roles = false;
        box->lines.clear();
        client = new OvcpClient;
        client->setAddress(QString("127.0.0.1:%1").arg(box->server.serverPort()));
        let = new LetIn(client);
        client->start();
        QTRY_VERIFY(client->connected() && client->may("admin"));
        let->show();
        QTRY_VERIFY(!code().isEmpty() && !client->pin().isEmpty());
        QVERIFY(let->roles().isEmpty() && let->says().isEmpty());
        QCOMPARE(box->lines.filter("PAIR").size(), 2);
        QVERIFY(box->lines.contains("PAIR") && box->lines.contains("PAIR LINK"));
    }

    void whoeverComesIsSaidAndTheNextOneGetsAnotherCode() {
        let->show();
        QTRY_COMPARE(code(), "11");
        box->push("PAIRED\r\n{\"name\":\"iPad\",\"readonly\":false,\"by\":\"Laptop\"}"); // by another computer's code
        box->push("PAIRED\r\n{\"name\":\"iPhone\",\"readonly\":false,\"by\":null}");
        QTRY_COMPARE(get("came").toString(), "iPhone");
        QVERIFY(code().isEmpty());
        let->show();
        QVERIFY(get("came").toString().isEmpty());
        QTRY_COMPARE(code(), "10");
    }

    // Requirements: DC-196. Without a box there is the PIN alone, and it is used up as well.
    void whoeverComesByThePinIsSaid() {
        box->box = false;
        let->show();
        QTRY_VERIFY(!client->pin().isEmpty() && !box->lines.filter("PAIR LINK").isEmpty());
        box->push("PAIRED\r\n{\"name\":\"iPad\",\"role\":\"dj\",\"by\":\"Laptop\"}");
        box->push("PAIRED\r\n{\"name\":\"Phone\",\"role\":\"volunteer\",\"by\":null}");
        QTRY_COMPARE(get("came").toString(), "Phone");
        QVERIFY(client->pin().isEmpty());
    }

    void aCodeThatRunsOutIsMadeAgain() {
        box->seconds = 6;
        let->show();
        QTRY_VERIFY_WITH_TIMEOUT(box->links >= 2, 5000);
        QVERIFY(box->lines.count("PAIR ROLE VOLUNTEER") >= 2);
    }

    void onAVenuesNetworkThereIsNoCodeForIt() {
        let->show();
        QTRY_COMPARE(code(), "11");
        box->venue = true;
        box->push("NETWORK\r\n{\"wifi\":\"venue\",\"own\":\"OV DJ\",\"venue\":\"Norrvik\"}");
        QTRY_COMPARE(get("wifi").toMap().value("venue").toString(), "Norrvik");
        QVERIFY(get("wifi").toMap().value("qr").toStringList().isEmpty());
        QTRY_COMPARE(code(), "10"); // its address may be another
        QVERIFY2(get("link").toMap().value("warns").toBool(), "a browser warns on the venue's network (#835)");
    }

    void anEngineThatIsNoBoxHasOnlyThePin() {
        box->box = false;
        let->show();
        QTRY_COMPARE(client->pin().value("pin").toString(), "482913");
        QTRY_VERIFY(!box->lines.filter("PAIR LINK").isEmpty());
        QTest::qWait(100);
        QVERIFY(get("open").toBool() && get("link").toMap().isEmpty() && get("wifi").toMap().isEmpty());
    }
};

QTEST_MAIN(TestLetIn)
#include "tst_letin.moc"
