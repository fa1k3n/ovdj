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
        QCOMPARE(s.engineUrl(), Settings::DefaultUrl);
        QVERIFY(!s.deck());
    }
    void remembersTheChoices() {
        {
            Settings s;
            QSignalSpy skin(&s, &Settings::skinChanged);
            s.setSkin("solarized-light");
            s.setCovers(false);
            s.setEngineUrl("nuc.local");
            QSignalSpy deck(&s, &Settings::deckChanged);
            s.setDeck(true);
            QCOMPARE(deck.count(), 1);
            QCOMPARE(skin.count(), 1);
        }
        Settings again;
        QCOMPARE(again.skin(), "solarized-light");
        QVERIFY(!again.covers());
        QCOMPARE(again.engineUrl(), "ws://nuc.local:7878/ws");
        QVERIFY(again.deck());
    }
    void ignoresWhatCannotBe() {
        Settings s;
        const QString skin = s.skin(), url = s.engineUrl();
        s.setSkin("comic-sans");
        s.setEngineUrl("http://example.org/");
        s.setEngineUrl("   ");
        QCOMPARE(s.skin(), skin);
        QCOMPARE(s.engineUrl(), url);
    }
    void normalizesEngineAddresses() {
        QCOMPARE(Settings::normalizeUrl("nuc.local"), "ws://nuc.local:7878/ws");
        QCOMPARE(Settings::normalizeUrl("192.168.1.10:9000"), "ws://192.168.1.10:9000/ws");
        QCOMPARE(Settings::normalizeUrl("ws://host:1234/ws"), "ws://host:1234/ws");
        QCOMPARE(Settings::normalizeUrl("wss://host/"), "wss://host:7878/ws");
        QCOMPARE(Settings::normalizeUrl("http://host"), "");
        QCOMPARE(Settings::normalizeUrl(""), "");
    }
};

QTEST_GUILESS_MAIN(TestSettings)
#include "tst_settings.moc"
