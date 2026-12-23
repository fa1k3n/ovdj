#include "settings.h"

#include <QDir>
#include <QFile>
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
        QVERIFY(s.mediaLanes()); // a new user sees where songs go (DC-76)
        QCOMPARE(s.songHeight(), 100);
        QCOMPARE(s.setupTab(), "server");
        QCOMPARE(s.songView() + s.songSort(), "coversartist");
        s.setSongView("grid");
        s.setSongView("shelf"); // no such view
        s.setSongSort("tempo");
        s.setSongSort("mood");
        s.setSongDown(true);
    }
    void remembersTheChoices() {
        {
            Settings s;
            QSignalSpy skin(&s, &Settings::skinChanged);
            s.setSkin("light");
            s.setFullScreen(true);
            s.setCovers(false);
            s.setSetupTab("deck");
            s.setSetupTab("cellar"); // no such tab
            s.setMediaLanes(false);
            s.setSongHeight(5); // never so low that it is gone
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
        QCOMPARE(again.setupTab(), "deck");
        QVERIFY(!again.mediaLanes());
        QCOMPARE(again.songHeight(), 30);
        QCOMPARE(again.songView() + again.songSort(), "gridtempo");
        QVERIFY(again.songDown());
        QCOMPARE(again.rcpAddress(), "nuc.local:5270");
        QVERIFY(again.deck());
    }
    /// DC-90: what RinkDJ left is looked for where the settings are, on Windows too.
    void theSettingsFolderIsTheSettingsOwn() {
        QCOMPARE(QDir(settingsFolder()).canonicalPath(), QDir(dir.path()).canonicalPath());
        QVERIFY(QFile::exists(settingsFolder() + "/puckspin/desktop.ini"));
    }
    void aLookFromBeforeBecomesTheNearestOne() {
        for (const auto &[was, is] : {std::pair{"lcars", "dark"}, {"solarized-dark", "dark"}, {"solarized-light", "light"}, {"dark", "dark"}}) {
            QSettings(QSettings::IniFormat, QSettings::UserScope, "puckspin", "desktop").setValue("skin", was);
            QCOMPARE(Settings().skin(), is);
        }
    }
    void ignoresWhatCannotBe() {
        Settings s;
        const QString skin = s.skin(), rcp = s.rcpAddress();
        s.setSkin("comic-sans");
        s.setRcpAddress("http://example.org/");
        s.setRcpAddress("   ");
        QCOMPARE(s.skin(), skin);
        QCOMPARE(s.rcpAddress(), rcp);
    }
    // DC-67: the desk's files under the old name (RinkDJ, #136) are moved once; the server's are left to it
    void movesTheFilesOfTheOldName() {
        QTemporaryDir config, docs;
        QDir(config.path()).mkpath("rinkdj");
        QDir(docs.path()).mkpath("RinkDJ");
        for (const QString f : {"rinkdj/desktop.ini", "rinkdj/deck.json", "rinkdj/default.toml"}) {
            QFile w(config.filePath(f));
            QVERIFY(w.open(QIODevice::WriteOnly));
            w.write(f.toUtf8());
        }
        QFile p(docs.filePath("RinkDJ/F14 - Brinken.json"));
        QVERIFY(p.open(QIODevice::WriteOnly));
        p.close();
        QCOMPARE(moveFromRinkDJ(config.path(), docs.path()).size(), 3);
        QVERIFY(QFile::exists(config.filePath("puckspin/desktop.ini")));
        QVERIFY(QFile::exists(config.filePath("puckspin/deck.json")));
        QVERIFY(QFile::exists(config.filePath("rinkdj/default.toml"))); // the server's
        QVERIFY(QFile::exists(docs.filePath("Puckspin/F14 - Brinken.json")));
        QVERIFY(!QFile::exists(docs.filePath("RinkDJ")));
        // once: never over the new ones
        QFile again(config.filePath("rinkdj/desktop.ini"));
        QVERIFY(again.open(QIODevice::WriteOnly));
        again.close();
        QVERIFY(moveFromRinkDJ(config.path(), docs.path()).isEmpty());
    }
};

QTEST_GUILESS_MAIN(TestSettings)
#include "tst_settings.moc"
