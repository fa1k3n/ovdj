// What the RCP terminal lists (DC-18): the kinds and arrows, hiding TIME events, the text it copies.
#include "rcpclient.h"
#include "rcplog.h"

#include <QTest>

class TestRcpLog : public QObject {
    Q_OBJECT

    static RcpMessage msg(RcpMessage::Kind k, int code, const QString &head, const QString &name, const QStringList &body = {}, const QString &req = {}) {
        RcpMessage m;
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
        auto e = RcpLog::fromMessage(msg(RcpMessage::Reply, 201, "201 PING OK", "PING", {"PONG"}, "k1-4"), t);
        QCOMPARE(e.kind, RcpLog::Ok);
        QCOMPARE(e.tag, "RES k1-4");
        QCOMPARE(RcpLog::plain(e), "21:06:15.004 ← 201 PING OK  [RES k1-4]\n    PONG");
        QCOMPARE(RcpLog::fromMessage(msg(RcpMessage::Reply, 401, "401 PLAY ERROR", "PLAY")).kind, RcpLog::Error);
        QCOMPARE(RcpLog::fromMessage(msg(RcpMessage::Reply, 500, "500 SESSION FAILED", "SESSION")).kind, RcpLog::Error);
        auto ev = RcpLog::fromMessage(msg(RcpMessage::Event, 101, "101 TIME", "TIME", {"{}"}));
        QCOMPARE(ev.kind, RcpLog::Event);
        QVERIFY(ev.isTime);
        QVERIFY(!RcpLog::fromMessage(msg(RcpMessage::Event, 101, "101 PLAY", "PLAY", {"{}"})).isTime);
        QCOMPARE(RcpLog::arrow(RcpLog::Sent), "→");
        QCOMPARE(RcpLog::arrow(RcpLog::Ok), "←");
        QCOMPARE(RcpLog::arrow(RcpLog::Event), "⇐");
    }

    void hidesTimeEvents() {
        RcpLog log;
        RcpLogView view(&log);
        log.append({QDateTime::currentDateTime(), RcpLog::Sent, "PLAY 1-60", {}, "REQ a-1"});
        log.append(RcpLog::fromMessage(msg(RcpMessage::Event, 101, "101 TIME", "TIME", {R"({"position":1000})"})));
        log.append(RcpLog::fromMessage(msg(RcpMessage::Event, 101, "101 PLAY", "PLAY", {R"({"layer":"1-60"})"})));
        QCOMPARE(view.rowCount(), 3);
        QVERIFY(view.text().contains("101 TIME"));
        view.setHideTime(true);
        QCOMPARE(view.rowCount(), 2);
        QVERIFY(!view.text().contains("101 TIME"));
        QVERIFY(view.text().contains("→ PLAY 1-60  [REQ a-1]"));
        QVERIFY(view.text().contains("⇐ 101 PLAY"));
        // the latest only
        QCOMPARE(view.text(1).count('\n'), 1);
        log.append(RcpLog::fromMessage(msg(RcpMessage::Event, 101, "101 TIME", "TIME", {"{}"})));
        QCOMPARE(view.rowCount(), 2);
        view.setHideTime(false);
        QCOMPARE(view.rowCount(), 4);
        view.clear();
        QCOMPARE(view.rowCount(), 0);
    }

    void hidesKeepalivePingsUnlessAsked() {
        RcpLog log;
        RcpLogView view(&log);
        log.append({QDateTime::currentDateTime(), RcpLog::Sent, "PING", {}, "REQ a-1", false, true});
        RcpMessage pong = msg(RcpMessage::Reply, 201, "201 PING OK", "PING", {"PONG"}, "a-1");
        pong.keepalive = true;
        log.append(RcpLog::fromMessage(pong));
        log.append({QDateTime::currentDateTime(), RcpLog::Sent, "PING", {}, "REQ a-2"}); // typed: shown
        QCOMPARE(view.rowCount(), 1);
        QVERIFY(!view.text().contains("REQ a-1"));
        view.setShowKeepalive(true);
        QCOMPARE(view.rowCount(), 3);
        QVERIFY(view.text().contains("RES a-1"));
    }

    void keepsTheLatest() {
        RcpLog log;
        for (int i = 0; i < RcpLog::Max + 10; ++i)
            log.append({QDateTime::currentDateTime(), RcpLog::Sent, QString("PING %1").arg(i), {}, {}});
        QVERIFY(log.rowCount() <= RcpLog::Max);
        QCOMPARE(log.entry(log.rowCount() - 1).head, QString("PING %1").arg(RcpLog::Max + 9));
    }

    void logsAClientsLines() {
        RcpClient client;
        RcpLog log;
        log.attach(&client);
        emit client.sentLine("PING", "a-1", false);
        emit client.received(msg(RcpMessage::Reply, 201, "201 PING OK", "PING", {"PONG"}, "a-1"));
        emit client.notice("connected to 127.0.0.1:5270");
        QCOMPARE(log.rowCount(), 3);
        QCOMPARE(log.data(log.index(0), RcpLog::KindRole).toString(), "sent");
        QCOMPARE(log.data(log.index(0), RcpLog::TagRole).toString(), "REQ a-1");
        QCOMPARE(log.data(log.index(1), RcpLog::KindRole).toString(), "ok");
        QCOMPARE(log.data(log.index(1), RcpLog::BodyRole).toStringList(), QStringList({"PONG"}));
        QCOMPARE(log.data(log.index(2), RcpLog::KindRole).toString(), "note");
    }
};

QTEST_GUILESS_MAIN(TestRcpLog)
#include "tst_rcplog.moc"
