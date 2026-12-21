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
        QCOMPARE(s.skin(), "dark");
        QVERIFY(!s.fullScreen());
        QVERIFY(s.covers());
        QCOMPARE(s.rcpAddress(), Settings::DefaultRcp);
        QVERIFY(!s.deck());
    }
    void remembersTheChoices() {
        {
            Settings s;
            QSignalSpy skin(&s, &Settings::skinChanged);
            s.setSkin("light");
            s.setFullScreen(true);
            s.setCovers(false);
            s.setRcpAddress("nuc.local");
            QSignalSpy deck(&s, &Settings::deckChanged);
            s.setDeck(true);
            QCOMPARE(deck.count(), 1);
            QCOMPARE(skin.count(), 1);
        }
        Settings again;
        QCOMPARE(again.skin(), "light");
        QVERIFY(again.fullScreen());
        QVERIFY(!again.covers());
        QCOMPARE(again.rcpAddress(), "nuc.local:5270");
        QVERIFY(again.deck());
    }
    void aLookFromBeforeBecomesTheNearestOne() {
        for (const auto &[was, is] : {std::pair{"lcars", "dark"}, {"solarized-dark", "dark"}, {"solarized-light", "light"}, {"dark", "dark"}}) {
            QSettings(QSettings::IniFormat, QSettings::UserScope, "rinkdj", "desktop").setValue("skin", was);
            QCOMPARE(Settings().skin(), is);
        }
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
