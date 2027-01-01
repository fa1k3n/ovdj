// How OV DJ Engine is (#737, DC-187), against a fake engine that says what it is told to.
#include "enginehealth.h"
#include "ovcpclient.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPointer>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTest>

class FakeEngine : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QPointer<QTcpSocket> sock;
    QStringList lines;
    QString access = "full", health = "201 SUBSCRIBE OK\r\n{\"channels\":{}}", first;

    FakeEngine() {
        server.listen(QHostAddress::LocalHost);
        connect(&server, &QTcpServer::newConnection, this, [this] {
            sock = server.nextPendingConnection();
            connect(sock, &QTcpSocket::readyRead, this, [this] {
                while (sock && sock->canReadLine()) {
                    const QString line = QString::fromUtf8(sock->readLine()).trimmed(), cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
                    lines << cmd;
                    QString out = "202 " + name + " OK";
                    if (name == "HELLO")
                        out = QString("201 HELLO OK\r\n{\"access\":\"%1\"}").arg(access);
                    else if (cmd == "SUBSCRIBE HEALTH")
                        out = health;
                    else if (cmd == "SUBSCRIBE")
                        out = "201 SUBSCRIBE OK\r\n{\"channels\":{}}";
                    else if (name == "CLS" || name == "SESSION" || name == "STREAMING" || name == "MEDIA")
                        out = "200 " + name + " OK\r\n";
                    sock->write(("RES " + line.section(' ', 1, 1) + " " + out + "\r\n").toUtf8());
                    if (cmd == "SUBSCRIBE HEALTH" && !first.isEmpty())
                        says(first);
                }
            });
        });
    }
    ~FakeEngine() override {
        if (sock) {
            sock->disconnect(this);
            sock->abort();
        }
    }
    void says(const QString &body) { sock->write(("101 HEALTH\r\n" + body + "\r\n").toUtf8()); }
    int asked() const { return int(lines.count("SUBSCRIBE HEALTH")); }
};

/// `now` of a kit where nothing is wrong, with more in it.
static QString kit(const QString &more = {}, const QString &is = "ok", const QString &says = R"({"text":"Everything is fine","text_id":"health.ok","text_values":{}})") {
    return QString(R"("now":{"is":"%1","says":[%2],"memory_mb":3792,"disk_mb":[21400,29000],"power":"ok","outputs":[{"channel":1,"name":"Play! 3","state":"ok"},{"channel":2,"name":"Play! 3","state":"ok"},{"channel":"PFL","name":"USB","state":"ok"}],"devices":[{"name":"Desk","by":"cable","signal":null,"delay":0.6},{"name":"Phone","by":"wifi","signal":-78,"delay":48.2}]%3},"limits":{"temp":[70,80],"site":[60]})")
        .arg(is, says, more);
}

class TestEngineHealth : public QObject {
    Q_OBJECT
    const QDateTime clock = QDateTime(QDate(2026, 12, 30), QTime(20, 5));

    struct Rig {
        FakeEngine e;
        OvcpClient c;
        EngineHealth h;
        explicit Rig(const QDateTime &t) : h(&c, [t] { return t; }) {}
        void start() {
            c.setAddress("127.0.0.1:" + QString::number(e.server.serverPort()));
            c.start();
        }
    };
    static QVariantMap row(const QVariantList &rows, const QString &is) {
        for (const QVariant &r : rows)
            if (r.toMap()["is"] == is)
                return r.toMap();
        return {};
    }

private slots:
    void onlyWhatIsAskedForAndWhyNot() {
        Rig r(clock);
        r.h.setOpen(true);
        QCOMPARE(r.h.why(), "Not connected to Engine.");
        r.h.setOpen(false);
        r.start();
        QTRY_VERIFY(r.e.lines.contains("SUBSCRIBE"));
        QTest::qWait(50);
        QCOMPARE(r.e.asked(), 0); // the page has not been opened
        r.e.health = "400 SUBSCRIBE ERROR";
        r.h.setOpen(true);
        QTRY_VERIFY(r.h.why().contains("too old"));
        QVERIFY(!r.h.there());
        QCOMPARE(r.e.asked(), 1);
        // and one that may only look
        Rig s(clock);
        s.e.access = "readonly";
        s.e.health = "503 SUBSCRIBE FAILED";
        s.start();
        s.h.setOpen(true);
        QTRY_VERIFY(s.h.why().contains("Only a DJ or an Admin"));
    }

    void whatAKitSays() {
        Rig r(clock);
        r.e.first = R"({"seq":2,"at":7200000,"hour":{"every":10000,"temp":[54.8,55.2],"cpu":[20,31],"cpu_engine":[7,7],"memory":[50,55],"dropouts":[0,0],"site":[3,11]},"game":{"every":60000,"temp":[55.2],"dropouts":[0]},)"
                    R"("marks":[{"at":5000000,"for":40000,"what":"output","name":"Play! 3"}],)" + kit(R"(,"wifi":{"is":"own","name":"OV DJ"},"site":"profixio")") + "}";
        r.start();
        r.h.setOpen(true);
        QTRY_VERIFY(r.h.there());
        QCOMPARE(r.h.top()["title"], "Everything is fine");
        QCOMPARE(r.h.top()["text"], "55 °C, no dropouts in the last hour, 2 devices, the live data is 11 s old");
        QCOMPARE(r.h.times(), QStringList({"19:05", "19:20", "19:35", "19:50", "20:05"}));
        const QVariantMap g = r.h.graphs();
        QCOMPARE(g["temp"].toMap()["value"], "55");
        QCOMPARE(g["temp"].toMap()["ticks"].toList(), QVariantList({40.0, 60.0, 90.0}));
        QCOMPARE(g["temp"].toMap()["limits"].toList()[1].toMap()["text"], "Slows down, 80 °C");
        QCOMPARE(g["site"].toMap()["unit"], "s · Profixio");
        QCOMPARE(g["press"].toMap()["empty"], "No song started by a press in the last hour");
        QCOMPARE(g["dropouts"].toMap()["empty"], "No dropouts in the last hour");
        const QVariantList uses = r.h.uses();
        QCOMPARE(row(uses, "memory")["unit"], "% of 4 GB");
        QCOMPARE(row(uses, "disk")["name"], "Card");
        QCOMPARE(row(uses, "disk")["value"], "21");
        QCOMPARE(row(uses, "power")["value"], "Good");
        QVERIFY(row(uses, "fan").isEmpty()); // it cannot say, so it is not there
        QVERIFY(row(uses, "cpu_spotify").isEmpty());
        // 7,200,000 is 20:05, so 5,000,000 is 36 min 40 s before it
        QCOMPARE(r.h.outputs()["note"], "Play! 3 was lost 19:28, back after 40 s");
        const QVariantList out = r.h.outputs()["rows"].toList();
        QCOMPARE(out[1].toMap()["name"], "Headphones");
        const QVariantList gap = out[0].toMap()["gaps"].toList().value(0).toList();
        QCOMPARE(qRound(gap[0].toDouble() * 1000), qRound((3600000 - 2200000) / 3600.0));
        QCOMPARE(r.h.devices()[0].toMap()["text"], "Cable");
        QCOMPARE(r.h.devices()[1].toMap()["text"], "Wi-Fi · weak");
        QCOMPARE(r.h.devices()[1].toMap()["value"], "49");
        QCOMPARE(r.h.wifi()["value"], "Its own");
        QCOMPARE(r.h.wifi()["rows"].toList()[1].toMap()["value"], "1");
    }

    void whatIsNewIsAdded() {
        Rig r(clock);
        r.e.first = R"({"seq":2,"at":10000,"hour":{"every":10000,"temp":[60],"dropouts":[0]},"game":{"every":60000,"temp":[60],"dropouts":[0]},"marks":[],)" + kit() + "}";
        r.start();
        r.h.setOpen(true);
        QTRY_VERIFY(r.h.there());
        r.e.says(R"({"seq":3,"at":20000,"point":{"temp":72.4,"press":46,"dropouts":2},"marks":[{"at":15000,"for":null,"what":"output","name":"Play! 3"}],)" + kit({}, "warn", R"({"text":"Hot: 72 °C","text_id":"health.hot","text_values":{"temp":72},"do":"Give Engine more air."},{"text":"2 dropouts in the last minute"})") + "}");
        QTRY_COMPARE(r.h.top()["is"], "warn");
        QCOMPARE(r.h.top()["title"], "Hot: 72 °C · 2 dropouts in the last minute");
        QCOMPARE(r.h.top()["text"], "Give Engine more air.");
        QVariantMap g = r.h.graphs();
        QCOMPARE(g["temp"].toMap()["points"].toList(), QVariantList({60, 72.4}));
        const QVariantList press = g["press"].toMap()["points"].toList();
        QVERIFY(press.size() == 2 && press[0].isNull() && press[1].toDouble() == 46);
        QCOMPARE(g["dropouts"].toMap()["value"], "2");
        QVERIFY(r.h.outputs()["note"].toString().startsWith("Play! 3 has been lost since"));
        // it is back: the same mark, with its end, and the press before is still the last
        r.e.says(R"({"seq":4,"at":30000,"point":{"temp":60,"dropouts":0},"marks":[{"at":15000,"for":9000,"what":"output","name":"Play! 3"}],)" + kit() + "}");
        QTRY_COMPARE(r.h.top()["is"], "ok");
        QVERIFY(r.h.outputs()["note"].toString().endsWith("back after 9 s"));
        QCOMPARE(r.h.graphs()["press"].toMap()["value"], "46");
        // no longer than an hour
        for (int i = 4; i < 380; ++i)
            r.e.says(QString(R"({"seq":%1,"at":%2,"point":{"temp":60,"dropouts":0},"marks":[],)").arg(i + 1).arg(i * 10000) + kit() + "}");
        QTRY_COMPARE_WITH_TIMEOUT(r.h.graphs()["temp"].toMap()["points"].toList().size(), 360, 10000);
        QCOMPARE(r.h.graphs()["dropouts"].toMap()["points"].toList().size(), 60);
    }

    void thisGameIsAskedForAnew() {
        Rig r(clock);
        r.e.first = R"({"seq":2,"at":7200000,"hour":{"every":10000,"temp":[60],"dropouts":[0]},"game":{"every":60000,"temp":[50,51,52],"dropouts":[0,1,0]},"marks":[],)" + kit() + "}";
        r.start();
        r.h.setOpen(true);
        QTRY_VERIFY(r.h.there());
        r.h.setGame(true);
        QCOMPARE(r.h.graphs()["temp"].toMap()["points"].toList().size(), 3);
        QCOMPARE(r.h.times().first(), "19:55"); // ten minutes at the least
        QTRY_COMPARE(r.e.asked(), 2);
        for (int i = 1; i <= 6; ++i)
            r.e.says(QString(R"({"seq":%1,"at":%2,"point":{"temp":60},"marks":[],)").arg(i + 3).arg(7200000 + i * 10000) + kit() + "}");
        QTRY_COMPARE(r.e.asked(), 3);
    }

    void aLaptopAndAVenuesWifi() {
        Rig r(clock);
        r.e.first = R"({"seq":2,"at":7200000,"hour":{"every":10000,"cpu":[12],"dropouts":[0],"signal":[-55]},"game":{"every":60000},"marks":[{"at":6500000,"for":50000,"what":"network","name":"Arena"}],"limits":{},)"
                    R"("now":{"is":"ok","says":[{"text":"Everything is fine"}],"disk_mb":[100000,500000],"outputs":[],"devices":[],"wifi":{"is":"venue","name":"Arena"}}})";
        r.start();
        r.h.setOpen(true);
        QTRY_VERIFY(r.h.there());
        QVERIFY(!r.h.graphs().contains("temp") && !r.h.graphs().contains("site"));
        QCOMPARE(row(r.h.uses(), "disk")["name"], "Disk");
        QVERIFY(row(r.h.uses(), "power").isEmpty());
        QCOMPARE(r.h.wifi()["title"], "The venue's Wi-Fi");
        QCOMPARE(r.h.wifi()["rows"].toList()[0].toMap()["unit"], "drop");
        QCOMPARE(r.h.wifi()["rows"].toList()[1].toMap()["value"], "Good");
        QCOMPARE(r.h.wifi()["note"], "Last dropped 19:53, back after 50 s");
        // Engine is gone, and what it said with it
        r.e.server.close();
        r.e.sock->abort();
        QTRY_VERIFY(!r.h.there());
        QCOMPARE(r.h.why(), "Not connected to Engine.");
    }
};
QTEST_GUILESS_MAIN(TestEngineHealth)
#include "tst_enginehealth.moc"
