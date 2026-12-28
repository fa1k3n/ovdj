// The emergency songs (#404, DC-141 to DC-143): offered when the box is gone, played by the clock, and stopped only by a press.
#include "localplay.h"
#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcplink.h"
#include "settings.h"

#include <QFile>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>
#include <QtEndian>

class TestLocalPlay : public QObject {
    Q_OBJECT
    QTemporaryDir dir;

    /// `ms` of silence.
    QString song(const QString &name, int ms) {
        const QString path = dir.filePath(name + ".wav");
        QFile f(path);
        if (!f.open(QIODevice::WriteOnly))
            return {};
        const quint32 size = 16 * ms;
        const auto n32 = [&](quint32 v) { v = qToLittleEndian(v); f.write(reinterpret_cast<const char *>(&v), 4); };
        const auto n16 = [&](quint16 v) { v = qToLittleEndian(v); f.write(reinterpret_cast<const char *>(&v), 2); };
        f.write("RIFF"); n32(36 + size); f.write("WAVEfmt "); n32(16); n16(1); n16(1); n32(8000); n32(16000); n16(2); n16(16);
        f.write("data"); n32(size); f.write(QByteArray(size, 0));
        return path;
    }

private slots:
    void initTestCase() {
        qputenv("OVDJ_SOUND", "null");
        QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, dir.path());
    }
    void nothingChosenNothingOffered() {
        Settings s;
        OvcpClient c;
        OvcpGame g(&c);
        OvcpLink link(&c);
        LocalPlay p(&link, &g, &s, nullptr, 50);
        QTest::qWait(200);
        QVERIFY(!p.offered());
        p.playBreak();
        p.playGoal();
        QCOMPARE(p.plays(), "");
        p.setGoal(QUrl::fromLocalFile(song("Goal", 300)));
        QTRY_VERIFY(p.offered());
        QCOMPARE(p.goal().value("name").toString(), "Goal");
        p.setGoal({});
        QVERIFY(!p.offered());
    }
    void theBreakSongsGoRoundPastOneThatFails() {
        Settings s;
        OvcpClient c;
        OvcpGame g(&c);
        OvcpLink link(&c);
        LocalPlay p(&link, &g, &s, nullptr, 50);
        p.addBreaks({QUrl::fromLocalFile(song("One", 300)), QUrl::fromLocalFile(dir.filePath("Away.wav")), QUrl::fromLocalFile(song("Two", 300))});
        QCOMPARE(p.breaks().size(), 3);
        QVERIFY(p.breaks().at(1).toMap().value("missing").toBool());
        p.playBreak();
        QCOMPARE(p.song(), "One");
        QTRY_COMPARE(p.song(), "Two");
        QVERIFY(p.error().contains("Away"));
        QTRY_COMPARE(p.song(), "One");
        p.stop();
        QTRY_COMPARE(p.plays(), "");
        // on from there
        p.playBreak();
        QTRY_COMPARE(p.song(), "Two");
        // Stop music stops this too
        g.stopMusic();
        QTRY_COMPARE(p.plays(), "");
        p.removeBreak(2);
        p.removeBreak(0);
        // none that can be played: it says so, and does not try for ever
        p.playBreak();
        QTRY_COMPARE(p.plays(), "");
        QVERIFY(p.error().contains("Away"));
        p.removeBreak(0);
        QCOMPARE(p.breaks().size(), 0);
        QCOMPARE(Settings().localBreaks().size(), 0);
    }
    void aBoxThatIsBackStopsNothing() {
        Settings s;
        OvcpClient c;
        OvcpGame g(&c);
        OvcpLink link(&c);
        LocalPlay p(&link, &g, &s, nullptr, 50);
        p.addBreaks({QUrl::fromLocalFile(song("Long", 5000))});
        QTRY_VERIFY(p.offered());
        p.playBreak();
        QVERIFY(!p.back());
        QTcpServer box;
        QVERIFY(box.listen(QHostAddress::LocalHost));
        connect(&box, &QTcpServer::newConnection, this, [&] {
            QTcpSocket *k = box.nextPendingConnection();
            connect(k, &QTcpSocket::readyRead, k, [k] {
                while (k->canReadLine()) {
                    const QByteArray l = k->readLine().trimmed(), cmd = l.split(' ').value(2);
                    k->write("RES " + l.split(' ').value(1) + " 201 " + cmd + " OK\r\n"
                             + (cmd == "HELLO" ? "{\"access\":\"full\"}" : cmd == "SUBSCRIBE" ? "{\"channels\":{}}" : "PONG") + "\r\n");
                }
            });
        });
        c.setAddress(QString("127.0.0.1:%1").arg(box.serverPort()));
        c.start();
        QTRY_VERIFY(p.back());
        QVERIFY(!p.offered());
        QTest::qWait(300);
        QCOMPARE(p.song(), "Long");
        p.stop();
        QTRY_VERIFY(p.plays().isEmpty());
        QVERIFY(!p.back());
        // tried while the box is there: no word of it being back
        p.playBreak();
        QVERIFY(p.trying() && !p.back());
    }
};

QTEST_GUILESS_MAIN(TestLocalPlay)
#include "tst_localplay.moc"
