#include "settings.h"

#include <QSignalSpy>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <QTest>

class TestSettings : public QObject {
    Q_OBJECT
    QTemporaryDir dir;
private slots:
    void initTestCase() {
        QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, dir.path());
    }
    void startsWithDefaults() {
        Settings s;
        QCOMPARE(s.skin(), "lcars");
        QVERIFY(s.covers());
        QCOMPARE(s.rcpAddress(), Settings::DefaultRcp);
        QVERIFY(!s.deck());
    }
    void remembersTheChoices() {
        {
            Settings s;
            QSignalSpy skin(&s, &Settings::skinChanged);
            s.setSkin("solarized-light");
            s.setCovers(false);
            s.setRcpAddress("nuc.local");
            QSignalSpy deck(&s, &Settings::deckChanged);
            s.setDeck(true);
            QCOMPARE(deck.count(), 1);
            QCOMPARE(skin.count(), 1);
        }
        Settings again;
        QCOMPARE(again.skin(), "solarized-light");
        QVERIFY(!again.covers());
        QCOMPARE(again.rcpAddress(), "nuc.local:5270");
        QVERIFY(again.deck());
    }
    void ignoresWhatCannotBe() {
        Settings s;
        const QString skin = s.skin(), rcp = s.rcpAddress();
        s.setSkin("comic-sans");
        s.setRcpAddress("ws://example.org/");
        s.setRcpAddress("   ");
        s.setRcpAddress("off");
        QCOMPARE(s.skin(), skin);
        QCOMPARE(s.rcpAddress(), rcp);
    }
    // the old engine's mode is gone (#23): `rcp=off` in an old desktop.ini means the default server
    void anOldRcpOffMeansTheDefaultServer() {
        QSettings(QSettings::IniFormat, QSettings::UserScope, "rinkdj", "desktop").setValue("rcp", "off");
        Settings s;
        QCOMPARE(s.rcpAddress(), Settings::DefaultRcp);
        QVERIFY(!Settings::rcpValid("off"));
        QVERIFY(Settings::rcpValid("nuc.local:5270"));
    }
};

QTEST_GUILESS_MAIN(TestSettings)
#include "tst_settings.moc"
