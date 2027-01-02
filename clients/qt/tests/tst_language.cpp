#include "language.h"
#include "ovcprules.h"

#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QRegularExpression>
#include <QTest>
#include <QXmlStreamReader>

// DC-110: the language of the texts, and that the catalogue has them all
class TestLanguage : public QObject {
    Q_OBJECT
private slots:
    void whichOne_data() {
        QTest::addColumn<QString>("choice");
        QTest::addColumn<QStringList>("computer");
        QTest::addColumn<QString>("is");
        QTest::newRow("the computer's") << "" << QStringList{"sv-SE", "en-US"} << "sv";
        QTest::newRow("the first it has") << "" << QStringList{"fi-FI", "sv-FI", "en"} << "sv";
        QTest::newRow("none of them") << "" << QStringList{"fi-FI", "de"} << "en";
        QTest::newRow("no language") << "" << QStringList{"C"} << "en";
        QTest::newRow("chosen") << "en" << QStringList{"sv-SE"} << "en";
        QTest::newRow("chosen, and unknown") << "xx" << QStringList{"sv_SE"} << "sv";
    }
    void whichOne() {
        QFETCH(QString, choice);
        QFETCH(QStringList, computer);
        QTEST(Language::of(choice, computer), "is");
    }

    void switches() {
        Language l;
        const QString english = OvcpRules::title("spotify:track:1");
        QVERIFY2(l.use("sv"), "the Swedish texts are not built in");
        QCOMPARE(l.now(), "sv");
        QCOMPARE(QLocale().language(), QLocale::Swedish);
        QVERIFY(OvcpRules::title("spotify:track:1") != english);
        QVERIFY(l.use("en"));
        QCOMPARE(OvcpRules::title("spotify:track:1"), english);
    }

    // what the server tells, by its ID (#259); one that is not known stays in the server's words
    void tellsTheServersMessages() {
        const QJsonObject none{{"id", "pfl.none"}, {"values", QJsonObject()}, {"text", "no headphones"}};
        const QJsonObject warning{{"message", "Listening ended: no headphones"}, {"id", "pfl.ended"}, {"values", QJsonObject{{"why", none}}}};
        const QJsonObject lane{{"id", "lane.none_playable"}, {"values", QJsonObject{{"lane", "{lane} 1"}}}, {"text", "x"}};
        const QJsonObject state{{"channels", QJsonObject{{"1", QJsonObject{{"output", QJsonObject{{"error", "gone"}, {"error_id", "output.gone"}, {"error_values", QJsonObject()}}}}}}},
                                {"warning", "new words"}, {"warning_id", "from.tomorrow"}, {"warning_values", QJsonObject()}, {"id", "a-game"}};
        Language l;
        QVERIFY(l.use("en"));
        QCOMPARE(Language::told(warning), warning);
        QVERIFY(l.use("sv"));
        QFile f(":/lang/engine.sv.json");
        QVERIFY(f.open(QIODevice::ReadOnly));
        const QJsonObject sv = QJsonDocument::fromJson(f.readAll()).object();
        QCOMPARE(Language::told(warning).value("message").toString(), sv["pfl.ended"].toString().replace("{why}", sv["pfl.none"].toString()));
        QCOMPARE(Language::text({{"id", "check.sound.bus_muted"}, {"values", QJsonObject{{"bus", "Music"}}}}),
                 sv["check.sound.bus_muted"].toString().replace("{bus}", "Musik")); // as the Set list says it (#910)
        QCOMPARE(Language::text(lane), sv["lane.none_playable"].toString().replace("{lane}", "{lane} 1"));
        const QJsonObject told = Language::told(state);
        QCOMPARE(told["channels"]["1"]["output"]["error"], sv["output.gone"]);
        QCOMPARE(told["warning"], "new words");
        QCOMPARE(told["id"], "a-game");
    }

    // every text has its Swedish, with the same places for values
    void complete() {
        QFile f(FIXTURES "/../../i18n/ovdj_sv.ts");
        QVERIFY(f.open(QIODevice::ReadOnly));
        QXmlStreamReader x(&f);
        QString source;
        int n = 0;
        // what plays the music is OV DJ Engine, in every language (#528); "server" only where its address is written
        const QRegularExpression never("\\b(the|this|a) box\\b|\\blåd(a|an|or|orna|ans)\\b", QRegularExpression::CaseInsensitiveOption | QRegularExpression::UseUnicodePropertiesOption),
            server("\\bserver", QRegularExpression::CaseInsensitiveOption);
        const QStringList address{"Server", "Server %1"};
        // Setup › Spotify says "box" in English, in the words that the owner approved: there it is the thing that is lent out (#733)
        const QStringList lent{"Keep me logged in on this box",
                               "Off: you are logged out when the box restarts, after 6 hours without a Spotify song, and when this device has been away for 4 hours."};
        const auto places = [](const QString &s) {
            QStringList l;
            for (auto i = QRegularExpression("%\\d").globalMatch(s); i.hasNext();)
                l << i.next().captured();
            l.sort();
            return l;
        };
        while (!x.atEnd()) {
            x.readNext();
            if (x.isStartElement() && x.name() == u"source")
                source = x.readElementText();
            else if (x.isStartElement() && x.name() == u"translation") {
                const bool unfinished = x.attributes().hasAttribute("type");
                const QString text = x.readElementText();
                QVERIFY2(!unfinished && !text.isEmpty(), qPrintable("no Swedish for: " + source));
                QVERIFY2(places(text) == places(source), qPrintable("other values in: " + text));
                for (const QString &s : {source, text}) {
                    QVERIFY2(!s.contains(never) || lent.contains(s), qPrintable("call it OV DJ Engine: " + s));
                    QVERIFY2(!s.contains(server) || address.contains(source), qPrintable("call it OV DJ Engine: " + s));
                }
                ++n;
            }
        }
        QVERIFY(!x.hasError());
        QVERIFY(n > 800);
    }
};

QTEST_GUILESS_MAIN(TestLanguage)
#include "tst_language.moc"
