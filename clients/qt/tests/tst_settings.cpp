#include "control.h"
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
        QVERIFY(!s.tourSeen()); // a new user gets the tour (#295)
        QVERIFY(s.covers());
        QCOMPARE(s.ovcpAddress(), Settings::DefaultOvcp);
        QVERIFY(s.controllers().isEmpty()); // DC-154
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
            s.setTourSeen(true);
            s.setCovers(false);
            s.setSetupTab("controllers");
            s.setSetupTab("cellar"); // no such tab
            s.setMediaLanes(false);
            s.setSongHeight(5); // never so low that it is gone
            s.setOvcpAddress("nuc.local");
            s.setControllers({QJsonObject{{"id", 1}, {"kind", "deck"}}});
            QCOMPARE(skin.count(), 1);
        }
        Settings again;
        QCOMPARE(again.skin(), "light");
        QVERIFY(again.fullScreen());
        QVERIFY(again.tourSeen());
        QVERIFY(!again.covers());
        QCOMPARE(again.setupTab(), "controllers");
        QVERIFY(!again.mediaLanes());
        QCOMPARE(again.songHeight(), 30);
        QCOMPARE(again.songView() + again.songSort(), "gridtempo");
        QVERIFY(again.songDown());
        QCOMPARE(again.ovcpAddress(), "nuc.local:5270");
        QCOMPARE(again.controllers(), (QJsonArray{QJsonObject{{"id", 1}, {"kind", "deck"}}}));
    }
    /// DC-155: what each kind had its own switch and settings for before there was a list is carried over once.
    void theSettingsFromBeforeBecomeControllers() {
        const auto ini = [&](const QVariantMap &v) {
            QSettings s(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop");
            s.clear();
            for (auto it = v.begin(); it != v.end(); ++it)
                s.setValue(it.key(), it.value());
        };
        const QString kept = QFileInfo(QSettings(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop").fileName()).absolutePath() + "/kept.ini";
        QSettings(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop").sync();
        QFile::remove(kept);
        QVERIFY(QFile::copy(settingsFolder() + "/ovdj-desktop/desktop.ini", kept));
        ini({{"deck", true}, {"deck-skin", "solarized-light"}, {"deck-brightness", 30}, {"deck-greet", false}, {"deck-meter", 4}, {"deck-announce", "toggle"}, {"deck-size", "5x3"},
             {"deck-keys", R"({"0,0":{"key":"pause"}})"}, {"deck-layout-mini", "announce,pad"}, {"shuttle", true}, {"shuttle-buttons", R"({"play":3})"},
             {"controller-layout", R"({"decks":{"a":"Home goal"},"controls":{}})"}, {"setupTab", "shuttle"}});
        {
            Settings s;
            QCOMPARE(s.setupTab(), "controllers");
            const QJsonArray all = s.controllers();
            QCOMPARE(all.size(), 3);
            const Control deck(all[0].toObject()), midi(all[1].toObject()), shuttle(all[2].toObject());
            QCOMPARE(deck.kind(), "deck");
            QVERIFY(deck.on() && deck.serial().isEmpty());
            QCOMPARE(deck.skin(), "solarized-light");
            QCOMPARE(deck.brightness(), 30);
            QVERIFY(!deck.greet());
            QCOMPARE(deck.meter(), 4);
            QCOMPARE(deck.announce(), "toggle");
            QCOMPARE(deck.size(), QSize(5, 3));
            QCOMPARE(deck.keys(), (QJsonObject{{"0,0", QJsonObject{{"key", "pause"}}}}));
            QCOMPARE(deck.layoutBefore("mini"), (QStringList{"announce", "pad"}));
            // it was set up and switched off: so it still is
            QCOMPARE(midi.kind(), "midi");
            QVERIFY(!midi.on());
            QCOMPARE(midi.layout()["decks"].toObject()["a"].toString(), "Home goal");
            QCOMPARE(shuttle.kind(), "shuttle");
            QVERIFY(shuttle.on());
            QCOMPARE(shuttle.announce(), "toggle"); // it went by the deck's setting
            QCOMPARE(shuttle.buttons().value()["play"].toInt(), 3);
        }
        // once: taken off the list, it does not come back
        Settings().setControllers({});
        QVERIFY(Settings().controllers().isEmpty());
        // with nothing used and nothing set there is nothing to carry over
        ini({{"deck", false}, {"deck-greet", false}});
        QVERIFY(Settings().controllers().isEmpty());
        // SD-07: the look the old helper kept in deck.json
        put(settingsFolder() + "/ovdj-desktop/deck.json", R"({"skin":"solarized-dark","brightness":40,"announce":20})");
        ini({{"deck", true}});
        const Control old(Settings().controllers()[0].toObject());
        QCOMPARE(old.skin(), "solarized-dark");
        QCOMPARE(old.brightness(), 40);
        QFile::remove(settingsFolder() + "/ovdj-desktop/deck.json");
        ini({});
        QSettings back(kept, QSettings::IniFormat);
        QSettings s(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop");
        for (const QString &k : back.allKeys())
            s.setValue(k, back.value(k));
    }
    /// DC-90: what RinkDJ left is looked for where the settings are, on Windows too.
    void theSettingsFolderIsTheSettingsOwn() {
        QCOMPARE(QDir(settingsFolder()).canonicalPath(), QDir(dir.path()).canonicalPath());
        QVERIFY(QFile::exists(settingsFolder() + "/ovdj-desktop/desktop.ini"));
    }
    void aLookFromBeforeBecomesTheNearestOne() {
        for (const auto &[was, is] : {std::pair{"lcars", "dark"}, {"solarized-dark", "dark"}, {"solarized-light", "light"}, {"dark", "dark"}}) {
            QSettings(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop").setValue("skin", was);
            QCOMPARE(Settings().skin(), is);
        }
    }
    void ignoresWhatCannotBe() {
        Settings s;
        const QString skin = s.skin(), ovcp = s.ovcpAddress();
        s.setSkin("comic-sans");
        s.setOvcpAddress("http://example.org/");
        s.setOvcpAddress("   ");
        QCOMPARE(s.skin(), skin);
        QCOMPARE(s.ovcpAddress(), ovcp);
    }
    static void put(const QString &path, const QByteArray &text = "x") {
        QDir().mkpath(QFileInfo(path).absolutePath());
        QFile f(path);
        QVERIFY(f.open(QIODevice::WriteOnly));
        f.write(text);
    }
    static QByteArray textOf(const QString &path) {
        QFile f(path);
        return f.open(QIODevice::ReadOnly) ? f.readAll() : QByteArray("not there");
    }
    // DC-108: Puckspin's folders are moved whole, with the pairing, and the loaded preset is found where it is now
    void movesPuckspinsFiles() {
        QTemporaryDir config, docs;
        const QString c = config.path(), d = docs.path();
        {
            QDir().mkpath(c + "/puckspin");
            QSettings s(c + "/puckspin/desktop.ini", QSettings::IniFormat);
            s.setValue("skin", "light");
            s.setValue("preset/path", d + "/Puckspin/F14 - Brinken.json");
        }
        put(c + "/puckspin/paired.json", "token");
        put(c + "/ovdj/default.toml", "venue");
        put(d + "/Puckspin/F14 - Brinken.json", "preset");
        QCOMPARE(moveOldNames(c, d).size(), 2);
        QCOMPARE(textOf(c + "/ovdj-desktop/paired.json"), "token");
        QCOMPARE(textOf(d + "/OV DJ/F14 - Brinken.json"), "preset");
        QCOMPARE(textOf(c + "/ovdj/default.toml"), "venue"); // the engine's
        QVERIFY(!QFile::exists(c + "/puckspin") && !QFile::exists(d + "/Puckspin"));
        const QSettings s(c + "/ovdj-desktop/desktop.ini", QSettings::IniFormat);
        QCOMPARE(s.value("skin").toString(), "light");
        QCOMPARE(s.value("preset/path").toString(), d + "/OV DJ/F14 - Brinken.json");
        // once: never over the new ones
        put(c + "/puckspin/desktop.ini", "old again");
        put(d + "/Puckspin/a.json");
        QVERIFY(moveOldNames(c, d).isEmpty());
        QVERIFY(textOf(c + "/ovdj-desktop/desktop.ini").contains("light"));
    }
    // DC-108: a preset the operator keeps in a place of their own stays there
    void aPresetElsewhereKeepsItsPath() {
        QTemporaryDir config, docs;
        put(config.path() + "/puckspin/desktop.ini", "[preset]\npath=/srv/club/Puckspin/a.json\n");
        QCOMPARE(moveOldNames(config.path(), docs.path()).size(), 1);
        QCOMPARE(QSettings(config.path() + "/ovdj-desktop/desktop.ini", QSettings::IniFormat).value("preset/path").toString(), "/srv/club/Puckspin/a.json");
    }
    // DC-122: the server's address and this computer's name were kept under the protocol's old name, RCP (#307)
    void takesOverTheOldProtocolsKeys() {
        QSettings s(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop");
        s.clear();
        s.setValue("rcp", "arena.local:5270");
        s.setValue("rcp-name", "Bench");
        s.sync();
        {
            Settings now;
            QCOMPARE(now.ovcpAddress(), "arena.local:5270");
            QCOMPARE(now.ovcpName(), "Bench");
        }
        s.sync();
        QVERIFY(!s.contains("rcp") && !s.contains("rcp-name"));
        QCOMPARE(s.value("ovcp").toString(), "arena.local:5270");
        // once: never over the new one
        s.setValue("rcp", "old.local:5270");
        s.sync();
        QCOMPARE(Settings().ovcpAddress(), "arena.local:5270");
        s.clear();
    }
    // DC-67: the app's files under its first name (RinkDJ, #136) are moved once; the engine's are left to it
    void movesTheFilesOfTheFirstName() {
        QTemporaryDir config, docs;
        const QString c = config.path(), d = docs.path();
        for (const char *f : {"desktop.ini", "deck.json", "default.toml"})
            put(c + "/rinkdj/" + f);
        put(d + "/RinkDJ/F14 - Brinken.json");
        QCOMPARE(moveOldNames(c, d).size(), 3);
        QVERIFY(QFile::exists(c + "/ovdj-desktop/desktop.ini"));
        QVERIFY(QFile::exists(c + "/ovdj-desktop/deck.json"));
        QVERIFY(QFile::exists(c + "/rinkdj/default.toml")); // the engine's
        QVERIFY(QFile::exists(d + "/OV DJ/F14 - Brinken.json"));
        QVERIFY(!QFile::exists(d + "/RinkDJ"));
        // once: never over the new ones
        put(c + "/rinkdj/desktop.ini");
        QVERIFY(moveOldNames(c, d).isEmpty());
    }
};

QTEST_GUILESS_MAIN(TestSettings)
#include "tst_settings.moc"
