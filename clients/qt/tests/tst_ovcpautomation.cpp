// The Automation view (#335, DC-128 to DC-131) against a fake server: the scripts and the instances as they are shown, and what is sent.
#include "ovcpautomation.h"
#include "ovcpclient.h"

#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTest>

class FakeEngine : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QPointer<QTcpSocket> sock;
    QStringList lines;
    QMap<QString, QString> says;
    QString state = R"("automation":[{"id":3,"script":"hand-over","name":"","on":true,"params":{"from":"1-60","to":"1-20"},"fired":"2026-12-24T19:42:07.000+01:00","handover":"1-60"}])";

    FakeEngine() {
        server.listen(QHostAddress::LocalHost);
        connect(&server, &QTcpServer::newConnection, this, [this] {
            sock = server.nextPendingConnection();
            connect(sock, &QTcpSocket::readyRead, this, [this] {
                while (sock && sock->canReadLine())
                    answer(QString::fromUtf8(sock->readLine()).trimmed());
            });
        });
    }
    ~FakeEngine() override {
        if (sock) {
            sock->disconnect(this);
            sock->abort();
        }
    }
    void push(const QString &t) { sock->write((t + "\r\n").toUtf8()); }
    void answer(const QString &line) {
        const QString res = "RES " + line.section(' ', 1, 1) + " ", cmd = line.section(' ', 2);
        lines << cmd;
        const QString name = cmd.section(' ', 0, 0);
        QString out;
        if (name == "HELLO")
            out = "201 HELLO OK\r\n{\"access\":\"full\"}";
        else if (cmd == "SUBSCRIBE")
            out = "201 SUBSCRIBE OK\r\n{\"channels\":{\"1\":{\"name\":\"Music\",\"layers\":{\"20\":{\"name\":\"Break music\"},\"60\":{\"name\":\"Home goal\"}}}},"
                  "\"session\":{\"name\":null,\"modified\":false}," + state + "}";
        else if (says.contains(cmd))
            out = says[cmd];
        else if (cmd.startsWith("AUTOMATION SET") || cmd.startsWith("AUTOMATION REMOVE"))
            out = "202 AUTOMATION OK";
        else if (name == "CLS" || name == "SESSION" || name == "STREAMING")
            out = "200 " + name + " OK\r\n";
        else
            out = "401 " + name + " ERROR";
        push(res + out);
    }
};

class TestOvcpAutomation : public QObject {
    Q_OBJECT
    FakeEngine *fake = nullptr;
    OvcpClient *client = nullptr;
    OvcpAutomation *view = nullptr;

    QVariantMap field(const QString &key) const {
        for (const QVariant &f : view->chosen()["fields"].toList())
            if (f.toMap()["key"] == key)
                return f.toMap();
        return {};
    }

private slots:
    /// DC-144: what a script shows is counted down here, from what the server said last.
    void aScriptCountsDownInTheGame() {
        const QString with = R"(101 AUTOMATION)" "\r\n" R"({"seq":1,"instances":[{"id":3,"script":"countdown","on":true,"params":{},"fired":null,"shows":[%1]}]})";
        QTRY_VERIFY(client->connected());
        QCOMPARE(view->countdown().size(), 0);
        fake->push(with.arg(R"({"label":{"en":"Entrance","sv":"Intåg"},"left":71500},{"label":"Hello"})"));
        QTRY_COMPARE(view->countdown().size(), 2);
        const auto at = [&](int i, const char *key) { return view->countdown().at(i).toMap().value(key).toString(); };
        QVERIFY(at(0, "label") == "Entrance" && at(1, "label") == "Hello");
        QVERIFY(at(0, "time") == "1:12" && at(1, "time").isEmpty());
        QSignalSpy counted(view, &OvcpAutomation::counted);
        QTRY_COMPARE(at(0, "time"), "1:11");
        QVERIFY(!counted.isEmpty() && at(0, "soon") == "false");
        fake->push(with.arg(R"({"label":"Entrance","left":900})"));
        QTRY_COMPARE(at(0, "time"), "0:01");
        QCOMPARE(at(0, "soon"), "true");
        QTRY_COMPARE(at(0, "time"), "0:00");
        fake->push(with.arg(""));
        QTRY_COMPARE(view->countdown().size(), 0);
    }
    void init() {
        fake = new FakeEngine;
        fake->says["AUTOMATION"] = "201 AUTOMATION OK\r\n{\"folder\":\"/srv/scripts\",\"scripts\":2,\"instances\":1}";
        fake->says["AUTOMATION SCRIPTS"] = "200 AUTOMATION OK\r\n"
            R"({"id":"hand-over","shipped":true,"name":{"en":"Hand over","sv":"Överlämning"},"about":{"en":"About it"},"line":{"en":"{from} to {to}, {length}"},"handover":{"from":"from","to":"to","how":"how","length":"length","beats":"beats"},"params":[)"
            R"({"key":"from","type":"lane","label":{"en":"From"}},{"key":"to","type":"lane","label":{"en":"To"}},)"
            R"({"key":"how","type":"choice","label":"How","default":"mix","of":[{"value":"mix","label":"Crossfade"},{"value":"beat","label":"On the beat"}]},)"
            R"({"key":"length","type":"seconds","label":"Length","default":4,"min":0,"max":60,"when":{"how":"mix"}},{"key":"beats","type":"number","label":"Beats","default":8,"min":1,"max":64,"when":{"how":"beat"}}]})" "\r\n"
            R"({"id":"mine","shipped":false,"name":"Mine","params":[],"error":"line 3: '=' expected"})" "\r\n"
            R"({"id":"goal-song","shipped":true,"name":"Goal song","params":[{"key":"home_players","type":"players","side":"home","label":"Players","optional":true}]})" "\r\n";
        fake->says["AUTOMATION LOG 300"] = "200 AUTOMATION OK\r\n"
            R"({"n":1,"at":"2026-12-24T19:42:07.000+01:00","instance":3,"script":"hand-over","name":"","kind":"sent","line":"PLAY 1-60 THEN 1-20 MIX 4000"})" "\r\n";
        client = new OvcpClient;
        client->setName("automation-test");
        client->setAddress(QString("127.0.0.1:%1").arg(fake->server.serverPort()));
        view = new OvcpAutomation(client);
        client->start();
        QTRY_VERIFY(!client->state().isEmpty() && view->scripts().size() == 3 && !view->log().isEmpty());
    }
    void cleanup() {
        delete view;
        delete client;
        delete fake;
    }

    /// Requirements: DC-128.
    void whatRunsIsShownInWords() {
        QVERIFY(view->known());
        const QVariantMap i = view->instances()[0].toMap(), l = view->log()[0].toMap();
        QCOMPARE(i["title"].toString(), "Hand over");
        QCOMPARE(i["says"].toString(), "Home goal to Break music, 4 s");
        QCOMPARE(i["fired"].toString(), "19:42");
        QCOMPARE(l["text"].toString(), "PLAY Home goal THEN Break music MIX 4000");
        QCOMPARE(l["time"].toString(), "19:42:07");
        fake->push("101 AUTOMATIONLOG\r\n" R"({"n":2,"at":"2026-12-24T19:50:00.000+01:00","instance":3,"script":"hand-over","name":"Mine","kind":"refused","line":"CUE 1-20 5","text":"no such song"})");
        QTRY_COMPARE(view->log().size(), 2);
        QCOMPARE(view->log()[0].toMap()["text"].toString(), "CUE Break music 5: refused (no such song)");
        QVERIFY(view->log()[0].toMap()["bad"].toBool());
    }

    /// Requirements: DC-129. The fields are the script's, those that count only; a change is sent at once, within its limits.
    void theChosenOneIsSet() {
        view->openLane("1-60");
        QCOMPARE(view->chosen()["id"].toInt(), 3);
        QCOMPARE(field("from")["value"].toString(), "1-60");
        QCOMPARE(field("to")["but"].toString(), "1-60");
        QCOMPARE(field("length")["text"].toString(), "4 s");
        QVERIFY(field("beats").isEmpty());
        view->step("length", 1);
        QTRY_VERIFY(fake->lines.contains(R"(AUTOMATION SET 3 PARAMS {"length":5})"));
        view->type("length", "2,5 s");
        QTRY_VERIFY(fake->lines.contains(R"(AUTOMATION SET 3 PARAMS {"length":2.5})"));
        view->type("length", "900");
        QTRY_VERIFY(fake->lines.contains(R"(AUTOMATION SET 3 PARAMS {"length":60})"));
        view->rename("  To \"music\" ");
        const QString named = "AUTOMATION SET 3 NAME \"To \\\"music\\\"\"";
        QTRY_VERIFY(fake->lines.contains(named));
        view->setOn(3, false);
        QTRY_VERIFY(fake->lines.contains("AUTOMATION SET 3 OFF"));
        fake->push("101 AUTOMATION\r\n" R"({"instances":[{"id":3,"script":"hand-over","name":"","on":false,"params":{"from":"1-60","to":"1-20","how":"beat"},"error":"the lane is gone"}]})");
        QTRY_VERIFY(field("length").isEmpty() && field("beats")["value"].toInt() == 8);
        QCOMPARE(view->instances()[0].toMap()["error"].toString(), "the lane is gone");
        fake->push("101 AUTOMATION\r\n" R"({"instances":[]})"); // removed by another screen
        QTRY_VERIFY(view->chosen().isEmpty() && view->instances().isEmpty());
    }

    /// Requirements: DC-137. A player is a number and a song; each number is there once, in their order.
    void playersAndTheirSongs() {
        view->begin("goal-song");
        QCOMPARE(field("home_players")["side"].toString(), "home");
        view->setPlayer("home_players", 17, "goals/a");
        view->setPlayer("home_players", 4, "goals/b");
        view->setPlayer("home_players", 17, "goals/c");
        QCOMPARE(field("home_players")["text"].toString(), "2");
        view->add();
        QTRY_VERIFY(fake->lines.contains(R"(AUTOMATION ADD goal-song PARAMS {"home_players":[{"clip":"goals/b","number":4},{"clip":"goals/c","number":17}]})"));
        view->removePlayer("home_players", 4);
        view->removePlayer("home_players", 17);
        QVERIFY(field("home_players")["value"].isNull());
    }

    /// Requirements: DC-129. A new one is filled in here, and made when nothing is missing.
    void aNewOneIsMade() {
        fake->says[R"(AUTOMATION ADD hand-over PARAMS {"from":"1-20","to":"1-60"})"] = "201 AUTOMATION OK\r\n{\"id\":4,\"script\":\"hand-over\",\"name\":\"\",\"on\":true,\"params\":{}}";
        view->begin("hand-over");
        QVERIFY(!view->chosen()["ready"].toBool());
        view->set("from", "1-20");
        view->set("to", "1-60");
        view->set("length", 9);
        view->set("length", QVariant()); // as the script has it again
        QVERIFY(view->chosen()["ready"].toBool());
        QVERIFY(fake->lines.filter("AUTOMATION ADD").isEmpty());
        view->add();
        QTRY_VERIFY(!fake->lines.filter("AUTOMATION ADD").isEmpty());
        QTRY_VERIFY(view->chosen().isEmpty() || view->chosen()["id"].toInt() == 4);
    }

    /// Requirements: DC-131.
    void theScriptsShippedAndOwn() {
        const QVariantMap a = view->scripts()[0].toMap(), b = view->scripts()[2].toMap();
        QVERIFY(a["shipped"].toBool() && !b["shipped"].toBool());
        QCOMPARE(b["error"].toString(), "line 3: '=' expected");
        QCOMPARE(view->folder(), "/srv/scripts");
        fake->says["AUTOMATION SCRIPT hand-over"] = "201 AUTOMATION OK\r\n{\"id\":\"hand-over\",\"shipped\":true,\"text\":\"return {}\\n\"}";
        view->read("hand-over");
        QTRY_COMPARE(view->reading()["text"].toString(), "return {}\n");
        QVERIFY(view->reading()["shipped"].toBool());
        QSignalSpy refused(view, &OvcpAutomation::refused);
        view->read("nothing");
        QTRY_COMPARE(refused.size(), 1);
    }
};

QTEST_GUILESS_MAIN(TestOvcpAutomation)
#include "tst_ovcpautomation.moc"
