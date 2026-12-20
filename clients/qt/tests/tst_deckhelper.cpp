#include "deckhelper.h"

#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>

// The helper is played by small shell scripts: they write their arguments to a file, print the status lines
// rinkdj-deck prints, and wait (or stop, to be started again).
class TestDeckHelper : public QObject {
    Q_OBJECT
    QTemporaryDir dir;

    QString script(const QString &name, const QString &body) {
        const QString path = dir.filePath(name);
        QFile f(path);
        if (!f.open(QIODevice::WriteOnly))
            qFatal("cannot write %s", qPrintable(path));
        f.write(("#!/bin/sh\n" + body).toUtf8());
        f.close();
        f.setPermissions(f.permissions() | QFileDevice::ExeOwner);
        return path;
    }
    QString read(const QString &name) {
        QFile f(dir.filePath(name));
        if (!f.open(QIODevice::ReadOnly))
            return {};
        return QString::fromUtf8(f.readAll());
    }

private slots:
    void offByDefault() {
        DeckHelper h;
        QVERIFY(!h.enabled());
        QVERIFY(!h.running());
        QVERIFY(!h.rcpConnected());
    }

    /// SD-12: on starts the helper with the app's RCP address, and reads its status; off stops it.
    void startsAndStopsWithTheSetting() {
        DeckHelper h;
        h.setProgram(script("deck.sh", QString("echo \"$@\" > %1/args\necho 'rcp connected'\necho 'deck disconnected'\nexec sleep 30\n").arg(dir.path())));
        h.setRcpAddress("127.0.0.1:5999");
        h.setConfigFile(dir.filePath("deck.json"));
        h.setEnabled(true);
        QTRY_VERIFY(h.running());
        QTRY_VERIFY(h.rcpConnected());
        QVERIFY(!h.deckConnected());
        QTRY_COMPARE(read("args").trimmed(), QString("--rcp 127.0.0.1:5999 --config %1 --exit-with-stdin").arg(dir.filePath("deck.json")));
        const qint64 pid = h.pid();
        QVERIFY(pid > 0);
        h.setEnabled(false);
        QVERIFY(!h.running());
        QVERIFY(!h.rcpConnected());
        QVERIFY(!QFile::exists(QString("/proc/%1").arg(pid)));
    }

    /// SD-12: a helper that stops by itself is started again; quitting stops it for good.
    void startsAgainWhenItStops() {
        DeckHelper h;
        h.setProgram(script("dies.sh", QString("echo x >> %1/starts\necho 'rcp connected'\nexit 1\n").arg(dir.path())));
        h.setRcpAddress("127.0.0.1:5999");
        h.setEnabled(true);
        QTRY_VERIFY_WITH_TIMEOUT(read("starts").count('x') >= 2, 6000);
        QVERIFY(!h.error().isEmpty() || h.running());
        h.setEnabled(false);
        const int n = read("starts").count('x');
        QTest::qWait(2500);
        QCOMPARE(read("starts").count('x'), n);
    }

    void saysWhyItCannotStart() {
        DeckHelper h;
        h.setProgram(dir.filePath("nothing-here"));
        h.setRcpAddress("127.0.0.1:5999");
        h.setEnabled(true);
        QTRY_VERIFY(!h.error().isEmpty());
        QVERIFY(!h.running());

        DeckHelper off;
        off.setProgram(script("never.sh", QString("echo x >> %1/never\n").arg(dir.path())));
        off.setRcpAddress("off");
        off.setEnabled(true);
        QVERIFY(!off.running());
        QCOMPARE(off.error(), "No RCP server is set");
    }

    /// SD-07: the deck's skin and brightness go to its own file, keeping what else is there.
    void writesTheDecksSettings() {
        DeckHelper h;
        h.setConfigFile(dir.filePath("cfg/deck.json"));
        QCOMPARE(h.skin(), "lcars");
        QCOMPARE(h.brightness(), 70);
        QSignalSpy spy(&h, &DeckHelper::configChanged);
        h.setSkin("solarized-dark");
        h.setSkin("comic-sans");
        h.setBrightness(150);
        QCOMPARE(spy.count(), 2);
        QCOMPARE(h.skin(), "solarized-dark");
        QCOMPARE(h.brightness(), 100);
        QFile f(dir.filePath("cfg/deck.json"));
        QVERIFY(f.open(QIODevice::ReadWrite));
        QJsonObject o = QJsonDocument::fromJson(f.readAll()).object();
        o["announce"] = 30;
        f.resize(0);
        f.write(QJsonDocument(o).toJson());
        f.close();
        h.setBrightness(40);
        QVERIFY(f.open(QIODevice::ReadOnly));
        o = QJsonDocument::fromJson(f.readAll()).object();
        QCOMPARE(o.value("announce").toInt(), 30);
        QCOMPARE(o.value("brightness").toInt(), 40);
        QCOMPARE(o.value("skin").toString(), "solarized-dark");
    }
};

QTEST_GUILESS_MAIN(TestDeckHelper)
#include "tst_deckhelper.moc"
