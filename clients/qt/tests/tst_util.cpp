#include "util.h"

#include <QTest>
#include <cmath>

class TestUtil : public QObject {
    Q_OBJECT
private slots:
    // a plain FileDialog closes the desk for presses while it is open, Stop now too (#707): FileWindow.qml is used for all of them.
    // Requirements: DC-164.
    void everyFileWindowLeavesStopNowAlone() {
        const QDir dir(QML_DIR);
        const auto read = [&](const QString &name) { QFile f(dir.filePath(name)); return f.open(QIODevice::ReadOnly) ? QString::fromUtf8(f.readAll()) : QString(); };
        static const QRegularExpression plain("\\b(FileDialog|FolderDialog|ColorDialog|FontDialog|MessageDialog)\\s*\\{");
        static const QRegularExpression ours("\\bFileWindow\\s*\\{\\s*id:\\s*(\\w+)");
        int found = 0;
        for (const QString &name : dir.entryList({"*.qml"}, QDir::Files)) {
            const QString text = read(name);
            if (name != "FileWindow.qml")
                QVERIFY2(!text.contains(plain), qPrintable(name));
            for (auto it = ours.globalMatch(text); it.hasNext(); ++found)
                QVERIFY2(!text.contains(it.next().captured(1) + ".open()"), qPrintable(name + ": open it with choose()"));
        }
        QCOMPARE(found, 9);
    }
    void formatsTimes() {
        QCOMPARE(Util::fmt(0), "0:00");
        QCOMPARE(Util::fmt(75.4), "1:15");
        QCOMPARE(Util::fmt(59.6), "1:00");
        QCOMPARE(Util::fmt(1200), "20:00");
        QCOMPARE(Util::fmt(-3), "0:00");
        QCOMPARE(Util::fmt1(75.44), "1:15.4");
        QCOMPARE(Util::fmt1(3.5), "0:03.5");
        QCOMPARE(Util::fmt1(59.96), "1:00.0");
    }
    // What is typed in Media's fields. Requirements: DC-76
    void readsATypedTime() {
        QCOMPARE(Util::seconds("1:15.4"), 75.4);
        QCOMPARE(Util::seconds(" 0:21,5 "), 21.5);
        QCOMPARE(Util::seconds("75.4"), 75.4);
        QCOMPARE(Util::seconds("17.5 s"), 17.5);
        QCOMPARE(Util::seconds("1:02:03"), 3723.0);
        QCOMPARE(Util::seconds("0"), 0.0);
        for (const char *bad : {"", "abc", "1:75", "-3", "1:", ":30", "1:2:3:4", "nan", "inf"})
            QCOMPARE(Util::seconds(bad), -1.0);
    }
    void readsATypedLevel() {
        QCOMPARE(Util::decibels("+3.0 dB"), 3.0);
        QCOMPARE(Util::decibels("3"), 3.0);
        QCOMPARE(Util::decibels("-2,5"), -2.5);
        QCOMPARE(Util::decibels("\u2212" "2.5 db"), -2.5);
        for (const char *bad : {"", "loud", "+-3", "nan"})
            QVERIFY(std::isnan(Util::decibels(bad)));
    }
    /// DC-90: a file dialog opens in the right folder on every system.
    void fileAddresses() {
        QCOMPARE(Util::fileUrl("/home/x/OV DJ/a b#1.json").toString(QUrl::FullyEncoded), "file:///home/x/OV%20DJ/a%20b%231.json");
#ifdef Q_OS_WIN
        QCOMPARE(Util::fileUrl("C:/Users/x/Documents/OV DJ").toString(), "file:///C:/Users/x/Documents/OV DJ");
#endif
    }
    void measuresContrast() {
        QCOMPARE(qRound(Util::contrast(Qt::black, Qt::white) * 10), 210);
        QCOMPARE(Util::contrast(QColor("#777777"), QColor("#777777")), 1.0);
    }
};

QTEST_GUILESS_MAIN(TestUtil)
#include "tst_util.moc"
