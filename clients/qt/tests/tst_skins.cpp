// Every skin defines every token, and its text can be read (DC-10).
#include "util.h"

#include <QColor>
#include <QFile>
#include <QRegularExpression>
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
    /// In-game's own colours: words, small ones too, where they stand on the arena itself (DC-10).
    void inGameWordsCanBeRead() {
        QFile f(QML_DIR "/OvcpLook.qml");
        QVERIFY(f.open(QIODevice::ReadOnly));
        const QString qml = QString::fromUtf8(f.readAll());
        for (const char *token : {"text", "mute", "acc", "home", "pink", "violet", "yellow", "ok", "danger", "coral", "navtext", "annsub", "stopnow", "stopnow2", "emptyName"}) {
            const auto m = QRegularExpression(QString("color %1: light \\? \"(#\\w{6})\" : \"(#\\w{6})\"").arg(token)).match(qml);
            QVERIFY2(m.hasMatch(), token);
            QVERIFY2(Util::contrast(QColor(m.captured(1)), QColor("#ddd6c3")) >= 4.5, token);
            QVERIFY2(Util::contrast(QColor(m.captured(2)), QColor("#173a40")) >= 3.0, token);
        }
    }
};

QTEST_GUILESS_MAIN(TestSkins)
#include "tst_skins.moc"
