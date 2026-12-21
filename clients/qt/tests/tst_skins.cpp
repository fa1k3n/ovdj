// Every skin defines every token, and its text can be read (DC-10).
#include "util.h"

#include <QTest>

class TestSkins : public QObject {
    Q_OBJECT
    const QStringList skins{"dark", "light", "lcars", "solarized-dark", "solarized-light"};
    const QStringList colours{"bg", "panel", "panel2", "line", "ink", "strong", "mute", "onAcc", "acc", "home", "away", "pause", "blue",
                              "pen", "warn", "danger", "ok", "warm", "ice", "boards", "rblue", "rred", "led", "sb"};
private slots:
    void everySkinHasEveryToken() {
        for (const QString &s : skins) {
            const QVariantMap t = Util::skin(s);
            for (const QString &c : colours)
                QVERIFY2(QColor::isValidColorName(t.value(c).toString()), qPrintable(s + ": " + c));
            for (const char *k : {"font", "num", "upper", "tracking", "radius", "pill", "gap"})
                QVERIFY2(t.contains(k), qPrintable(s + ": " + k));
        }
        QCOMPARE(Util::skin("nonsense"), Util::skin("lcars"));
    }
    void textCanBeRead_data() {
        QTest::addColumn<QString>("skin");
        QTest::addColumn<QString>("text");
        QTest::addColumn<QString>("on");
        for (const QString &s : skins) {
            for (const char *bg : {"bg", "panel", "panel2"}) {
                QTest::addRow("%s ink on %s", qPrintable(s), bg) << s << "ink" << bg;
                QTest::addRow("%s strong on %s", qPrintable(s), bg) << s << "strong" << bg;
            }
            for (const char *bg : {"bg", "panel"})
                QTest::addRow("%s mute on %s", qPrintable(s), bg) << s << "mute" << bg;
            QTest::addRow("%s button text", qPrintable(s)) << s << "onAcc" << "acc";
            QTest::addRow("%s scoreboard", qPrintable(s)) << s << "led" << "sb";
        }
    }
    void textCanBeRead() {
        QFETCH(QString, skin);
        QFETCH(QString, text);
        QFETCH(QString, on);
        const QVariantMap t = Util::skin(skin);
        const double ratio = Util::contrast(QColor(t[text].toString()), QColor(t[on].toString()));
        QVERIFY2(ratio >= 4.5, qPrintable(QString("%1 on %2 in %3 is %4:1").arg(text, on, skin).arg(ratio, 0, 'f', 2)));
    }
};

QTEST_GUILESS_MAIN(TestSkins)
#include "tst_skins.moc"
