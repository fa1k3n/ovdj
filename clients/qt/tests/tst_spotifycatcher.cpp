// The catcher passes the browser's return from the Spotify sign in on to the OVCP server (SP-03).
#include <QSignalSpy>
#include <QTcpSocket>
#include <QTest>
#include <atomic>
#include <thread>

#include "spotifycatcher.h"

class TestSpotifyCatcher : public QObject {
    Q_OBJECT

    static QByteArray get(quint16 port, const QByteArray &path) {
        QTcpSocket s;
        s.connectToHost(QHostAddress::LocalHost, port);
        if (!s.waitForConnected(2000))
            return {};
        s.write("GET " + path + " HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        QByteArray all;
        while (s.waitForReadyRead(2000))
            all += s.readAll();
        return all;
    }

private slots:
    void passesOnTheAddressTheBrowserCameBackTo() {
        SpotifyCatcher c(0); // any free port
        QVERIFY(c.setActive(true));
        QSignalSpy got(&c, &SpotifyCatcher::redirected);
        QByteArray reply;
        std::atomic<bool> done = false;
        std::thread t([&] { reply = get(c.port(), "/login?code=AQ1&state=s9"); done = true; });
        QTRY_VERIFY(done.load()); // the page goes out from this thread's event loop: not blocked by join before it has
        t.join();
        QCOMPARE(got.count(), 1);
        QCOMPARE(got.at(0).at(0).toString(), QString("http://127.0.0.1:%1/login?code=AQ1&state=s9").arg(c.port()));
        QVERIFY(reply.startsWith("HTTP/1.1 200 OK"));
        QVERIFY(reply.contains("close this page"));
    }

    void otherPathsAreNotFound() {
        SpotifyCatcher c(0);
        QVERIFY(c.setActive(true));
        QSignalSpy got(&c, &SpotifyCatcher::redirected);
        QByteArray reply;
        std::atomic<bool> done = false;
        std::thread t([&] { reply = get(c.port(), "/favicon.ico"); done = true; });
        QTRY_VERIFY(done.load());
        t.join();
        QVERIFY(reply.startsWith("HTTP/1.1 404"));
        QCOMPARE(got.count(), 0);
    }

    void stopsListeningWhenNoLoginIsPending() {
        SpotifyCatcher c(0);
        QVERIFY(c.setActive(true));
        QVERIFY(c.isListening());
        QVERIFY(!c.setActive(false));
        QVERIFY(!c.isListening());
    }

    void staysOutOfTheWayWhenThePortIsTaken() {
        QTcpServer other;
        QVERIFY(other.listen(QHostAddress::LocalHost, 0));
        SpotifyCatcher c(other.serverPort());
        QVERIFY(!c.setActive(true));
    }
};

QTEST_MAIN(TestSpotifyCatcher)
#include "tst_spotifycatcher.moc"
