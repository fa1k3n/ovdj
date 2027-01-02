// What the OVCP terminal lists (DC-18): the kinds and arrows, hiding TIME events, the text it copies.
#include "ovcpclient.h"
#include "ovcplog.h"

#include <QTest>

class TestOvcpLog : public QObject {
    Q_OBJECT

    static OvcpMessage msg(OvcpMessage::Kind k, int code, const QString &head, const QString &name, const QStringList &body = {}, const QString &req = {}) {
        OvcpMessage m;
        m.kind = k;
        m.code = code;
        m.head = head;
        m.name = name;
        m.body = body;
        m.req = req;
        return m;
    }

private slots:
    void kindsAndArrows() {
        const QDateTime t(QDate(2026, 12, 20), QTime(21, 6, 15, 4));
        auto e = OvcpLog::fromMessage(msg(OvcpMessage::Reply, 201, "201 PING OK", "PING", {"PONG"}, "k1-4"), t);
        QCOMPARE(e.kind, OvcpLog::Ok);
        QCOMPARE(e.tag, "RES k1-4");
        QCOMPARE(OvcpLog::plain(e), "21:06:15.004 ← 201 PING OK  [RES k1-4]\n    PONG");
        QCOMPARE(OvcpLog::fromMessage(msg(OvcpMessage::Reply, 401, "401 PLAY ERROR", "PLAY")).kind, OvcpLog::Error);
        QCOMPARE(OvcpLog::fromMessage(msg(OvcpMessage::Reply, 500, "500 SESSION FAILED", "SESSION")).kind, OvcpLog::Error);
        auto ev = OvcpLog::fromMessage(msg(OvcpMessage::Event, 101, "101 TIME", "TIME", {"{}"}));
        QCOMPARE(ev.kind, OvcpLog::Event);
        QVERIFY(ev.isTime);
        QVERIFY(!OvcpLog::fromMessage(msg(OvcpMessage::Event, 101, "101 PLAY", "PLAY", {"{}"})).isTime);
        QCOMPARE(OvcpLog::arrow(OvcpLog::Sent), "→");
        QCOMPARE(OvcpLog::arrow(OvcpLog::Ok), "←");
        QCOMPARE(OvcpLog::arrow(OvcpLog::Event), "⇐");
    }

    /// DC-92, #878: the box's own Wi-Fi password in the answer to NETWORK.
    void aWifiPasswordIsNotShown() {
        const auto shown = [](const QString &name, const QString &body) { return OvcpLog::plain(OvcpLog::fromMessage(msg(OvcpMessage::Reply, 201, "201 " + name + " OK", name, {body}))); };
        const QString e = shown("NETWORK", "{\"own\":\"OV DJ 1\",\"password\":\"ab\\\"cd-efgh\",\"address\":null}");
        QVERIFY2(e.contains(QString("{\"own\":\"OV DJ 1\",\"password\":\"…\",\"address\":null}")), qPrintable(e));
        const QString q = shown("NETWORK", "{\"password\":\"abcd\",\"qr\":[\"0110\",\"1001\"],\"own\":\"OV DJ 1\"}");
        QVERIFY2(q.contains("\"qr\":\"…\",\"own\"") && !q.contains("0110"), qPrintable(q));
        QVERIFY(shown("NETWORK", "{\"password\":null}").contains("{\"password\":null}"));
        QVERIFY(shown("PLAY", "{\"password\":\"x\"}").contains("{\"password\":\"x\"}"));
    }

    void hidesTimeEvents() {
        OvcpLog log;
        OvcpLogView view(&log);
        log.append({QDateTime::currentDateTime(), OvcpLog::Sent, "PLAY 1-60", {}, "REQ a-1"});
        log.append(OvcpLog::fromMessage(msg(OvcpMessage::Event, 101, "101 TIME", "TIME", {R"({"position":1000})"})));
        log.append(OvcpLog::fromMessage(msg(OvcpMessage::Event, 101, "101 PLAY", "PLAY", {R"({"layer":"1-60"})"})));
        QCOMPARE(view.rowCount(), 3);
        QVERIFY(view.text().contains("101 TIME"));
        view.setHideTime(true);
        QCOMPARE(view.rowCount(), 2);
        QVERIFY(!view.text().contains("101 TIME"));
        QVERIFY(view.text().contains("→ PLAY 1-60  [REQ a-1]"));
        QVERIFY(view.text().contains("⇐ 101 PLAY"));
        // the latest only
        QCOMPARE(view.text(1).count('\n'), 1);
        log.append(OvcpLog::fromMessage(msg(OvcpMessage::Event, 101, "101 TIME", "TIME", {"{}"})));
        QCOMPARE(view.rowCount(), 2);
        view.setHideTime(false);
        QCOMPARE(view.rowCount(), 4);
        view.clear();
        QCOMPARE(view.rowCount(), 0);
    }

    void hidesKeepalivePingsUnlessAsked() {
        OvcpLog log;
        OvcpLogView view(&log);
        log.append({QDateTime::currentDateTime(), OvcpLog::Sent, "PING", {}, "REQ a-1", false, true});
        OvcpMessage pong = msg(OvcpMessage::Reply, 201, "201 PING OK", "PING", {"PONG"}, "a-1");
        pong.keepalive = true;
        log.append(OvcpLog::fromMessage(pong));
        log.append({QDateTime::currentDateTime(), OvcpLog::Sent, "PING", {}, "REQ a-2"}); // typed: shown
        QCOMPARE(view.rowCount(), 1);
        QVERIFY(!view.text().contains("REQ a-1"));
        view.setShowKeepalive(true);
        QCOMPARE(view.rowCount(), 3);
        QVERIFY(view.text().contains("RES a-1"));
    }

    void keepsTheLatest() {
        OvcpLog log;
        for (int i = 0; i < OvcpLog::Max + 10; ++i)
            log.append({QDateTime::currentDateTime(), OvcpLog::Sent, QString("PING %1").arg(i), {}, {}});
        QVERIFY(log.rowCount() <= OvcpLog::Max);
        QCOMPARE(log.entry(log.rowCount() - 1).head, QString("PING %1").arg(OvcpLog::Max + 9));
    }

    void logsAClientsLines() {
        OvcpClient client;
        OvcpLog log;
        log.attach(&client);
        emit client.sentLine("PING", "a-1", false);
        emit client.received(msg(OvcpMessage::Reply, 201, "201 PING OK", "PING", {"PONG"}, "a-1"));
        emit client.notice("connected to 127.0.0.1:5270");
        QCOMPARE(log.rowCount(), 3);
        QCOMPARE(log.data(log.index(0), OvcpLog::KindRole).toString(), "sent");
        QCOMPARE(log.data(log.index(0), OvcpLog::TagRole).toString(), "REQ a-1");
        QCOMPARE(log.data(log.index(1), OvcpLog::KindRole).toString(), "ok");
        QCOMPARE(log.data(log.index(1), OvcpLog::BodyRole).toStringList(), QStringList({"PONG"}));
        QCOMPARE(log.data(log.index(2), OvcpLog::KindRole).toString(), "note");
    }
};

QTEST_GUILESS_MAIN(TestOvcpLog)
#include "tst_ovcplog.moc"
